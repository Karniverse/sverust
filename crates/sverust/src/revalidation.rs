use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use std::convert::Infallible;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use thiserror::Error;
use tokio::sync::broadcast;
use tokio_stream::StreamExt;
use tokio_stream::wrappers::BroadcastStream;

#[derive(Debug, Error)]
#[error("invalid revalidation path `{0}`")]
pub struct InvalidRevalidationPath(pub String);

#[derive(Debug, Clone)]
pub(crate) enum RevalidationMsg {
    Path { cursor: u64, path: String },
    Reset { cursor: u64 },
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

    pub fn close_streams(&self) {
        self.inner.closed.store(true, Ordering::Release);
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
        let rx = self.inner.tx.subscribe();
        let inner = Arc::clone(&self.inner);

        struct StreamGuard(Arc<RevalidatorInner>);
        impl Drop for StreamGuard {
            fn drop(&mut self) {
                self.0.active_streams.fetch_sub(1, Ordering::AcqRel);
            }
        }

        let guard = Arc::new(StreamGuard(inner));
        let live = BroadcastStream::new(rx).filter_map(move |item| {
            let _keep_alive = &guard;
            match item {
                Ok(RevalidationMsg::Path { cursor, path }) => Some(Ok::<Event, Infallible>(
                    Event::default()
                        .event("revalidate")
                        .id(cursor.to_string())
                        .data(path),
                )),
                Ok(RevalidationMsg::Reset { cursor }) => Some(Ok(Event::default()
                    .event("reset")
                    .id(cursor.to_string())
                    .data("all"))),
                Err(_) => Some(Ok(Event::default().event("reset").data("lagged"))),
            }
        });

        let stream = tokio_stream::iter(if needs_reset {
            vec![Ok::<Event, Infallible>(
                Event::default()
                    .event("reset")
                    .id(current_cursor.to_string())
                    .data("stale"),
            )]
        } else {
            vec![]
        })
        .chain(live);

        Sse::new(stream)
            .keep_alive(KeepAlive::default())
            .into_response()
    }
}
