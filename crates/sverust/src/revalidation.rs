use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use std::convert::Infallible;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::task::{Context, Poll};
use thiserror::Error;
use tokio::sync::broadcast;
use tokio_stream::Stream;
use tokio_stream::wrappers::BroadcastStream;

#[derive(Debug, Error)]
#[error("invalid revalidation path `{0}`")]
pub struct InvalidRevalidationPath(pub String);

#[derive(Debug, Clone)]
pub(crate) enum RevalidationMsg {
    Path { cursor: u64, path: String },
    Reset { cursor: u64 },
    Close,
}

/// Cloneable handle for broadcasting on-demand client cache invalidations over SSE.
#[derive(Clone)]
pub struct Revalidator {
    inner: Arc<RevalidatorInner>,
}

struct RevalidatorInner {
    tx: broadcast::Sender<RevalidationMsg>,
    cursor: AtomicU64,
    closed: AtomicBool,
    active_streams: AtomicUsize,
    stream_limit: usize,
}

struct StreamGuard(Arc<RevalidatorInner>);

impl Drop for StreamGuard {
    fn drop(&mut self) {
        self.0.active_streams.fetch_sub(1, Ordering::AcqRel);
    }
}

struct RevalidationStream {
    initial: Option<Event>,
    rx: BroadcastStream<RevalidationMsg>,
    _guard: StreamGuard,
}

impl Stream for RevalidationStream {
    type Item = Result<Event, Infallible>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        if let Some(ev) = self.initial.take() {
            return Poll::Ready(Some(Ok(ev)));
        }
        if self._guard.0.closed.load(Ordering::Acquire) {
            return Poll::Ready(None);
        }
        match Pin::new(&mut self.rx).poll_next(cx) {
            Poll::Ready(Some(Ok(RevalidationMsg::Path { cursor, path }))) => Poll::Ready(Some(Ok(
                Event::default()
                    .event("revalidate")
                    .id(cursor.to_string())
                    .data(path),
            ))),
            Poll::Ready(Some(Ok(RevalidationMsg::Reset { cursor }))) => Poll::Ready(Some(Ok(
                Event::default()
                    .event("reset")
                    .id(cursor.to_string())
                    .data("all"),
            ))),
            Poll::Ready(Some(Ok(RevalidationMsg::Close))) | Poll::Ready(None) => Poll::Ready(None),
            Poll::Ready(Some(Err(_))) => {
                Poll::Ready(Some(Ok(Event::default().event("reset").data("lagged"))))
            }
            Poll::Pending => Poll::Pending,
        }
    }
}

impl Revalidator {
    pub(crate) fn new(stream_limit: usize) -> Self {
        let (tx, _) = broadcast::channel(256);
        Self {
            inner: Arc::new(RevalidatorInner {
                tx,
                cursor: AtomicU64::new(0),
                closed: AtomicBool::new(false),
                active_streams: AtomicUsize::new(0),
                stream_limit: stream_limit.max(1),
            }),
        }
    }

    pub fn revalidate_path(&self, path: &str) -> Result<(), InvalidRevalidationPath> {
        if !path.starts_with('/')
            || path.starts_with("//")
            || path.contains(['?', '#', '\\'])
        {
            return Err(InvalidRevalidationPath(path.to_string()));
        }
        let cursor = self.inner.cursor.fetch_add(1, Ordering::Relaxed) + 1;
        let _ = self.inner.tx.send(RevalidationMsg::Path {
            cursor,
            path: path.to_string(),
        });
        Ok(())
    }

    pub fn revalidate_all(&self) {
        let cursor = self.inner.cursor.fetch_add(1, Ordering::Relaxed) + 1;
        let _ = self.inner.tx.send(RevalidationMsg::Reset { cursor });
    }

    /// Close all active SSE streams and return 204 No Content for subsequent subscriptions.
    pub fn close_streams(&self) {
        self.inner.closed.store(true, Ordering::Release);
        let _ = self.inner.tx.send(RevalidationMsg::Close);
    }

    pub(crate) fn sse_response(&self, since: u64) -> Response {
        if self.inner.closed.load(Ordering::Acquire) {
            return axum::http::StatusCode::NO_CONTENT.into_response();
        }
        let current = self.inner.active_streams.fetch_add(1, Ordering::AcqRel);
        if current >= self.inner.stream_limit {
            self.inner.active_streams.fetch_sub(1, Ordering::AcqRel);
            return axum::http::StatusCode::SERVICE_UNAVAILABLE.into_response();
        }

        let current_cursor = self.inner.cursor.load(Ordering::Acquire);
        let needs_reset = since > 0 && since < current_cursor;
        let rx = BroadcastStream::new(self.inner.tx.subscribe());
        let guard = StreamGuard(Arc::clone(&self.inner));

        // Re-check after subscribing so close_streams() racing with subscription cannot hang.
        if guard.0.closed.load(Ordering::Acquire) {
            return axum::http::StatusCode::NO_CONTENT.into_response();
        }

        let initial = if needs_reset {
            Some(
                Event::default()
                    .event("reset")
                    .id(current_cursor.to_string())
                    .data("stale"),
            )
        } else {
            None
        };

        Sse::new(RevalidationStream {
            initial,
            rx,
            _guard: guard,
        })
        .keep_alive(KeepAlive::default())
        .into_response()
    }
}
