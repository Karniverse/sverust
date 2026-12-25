use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;
use thiserror::Error;
use tokio::sync::oneshot;

use crate::SSR_STACK_SIZE;

/// Default idle duration before a Boa worker drops its `Context` and exits to reclaim memory.
pub const DEFAULT_IDLE_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Serialize)]
pub struct SsrMeta {
    pub path: String,
    pub locale: String,
    pub params: BTreeMap<String, String>,
}

/// Request sent into the in-process Svelte 5 SSR engine.
#[derive(Debug, Clone, Serialize)]
pub struct SsrRequest {
    pub id: String,
    pub props: serde_json::Value,
    pub meta: SsrMeta,
}

/// Rendered HTML fragments returned by Svelte 5's `svelte/server` `render()`.
#[derive(Debug, Clone, Deserialize)]
pub struct SsrOutput {
    pub head: String,
    pub body: String,
}

#[derive(Debug, Error)]
pub enum SsrError {
    #[error("SSR worker initialization failed: {0}")]
    Init(String),
    #[error("SSR render failed: {0}")]
    Render(String),
    #[error("SSR worker pool is unavailable")]
    Closed,
}

struct RenderJob {
    payload_json: String,
    reply: oneshot::Sender<Result<SsrOutput, SsrError>>,
}

struct PoolState {
    tx: Option<mpsc::Sender<RenderJob>>,
    rx: Option<Arc<Mutex<mpsc::Receiver<RenderJob>>>>,
    active_workers: usize,
}

/// Pure-Rust Boa worker pool holding one reused `boa_engine::Context` per worker thread.
///
/// Workers start lazily on the first dynamic render request and retire after `idle_timeout`
/// of inactivity (dropping their JS `Context` and exiting the thread to reclaim memory).
/// Set `idle_timeout` to `Duration::ZERO` to keep workers warm indefinitely.
#[derive(Clone)]
pub struct SsrWorkerPool {
    server_js: &'static str,
    worker_count: usize,
    idle_timeout: Duration,
    state: Arc<Mutex<PoolState>>,
}

impl SsrWorkerPool {
    pub fn new(server_js: &'static str, worker_count: usize) -> Self {
        Self::with_idle_timeout(server_js, worker_count, DEFAULT_IDLE_TIMEOUT)
    }

    pub fn with_idle_timeout(
        server_js: &'static str,
        worker_count: usize,
        idle_timeout: Duration,
    ) -> Self {
        Self {
            server_js,
            worker_count: worker_count.max(1),
            idle_timeout,
            state: Arc::new(Mutex::new(PoolState {
                tx: None,
                rx: None,
                active_workers: 0,
            })),
        }
    }

    /// Defaults to `1` worker for the lowest memory footprint (~4.5 MB per Boa context).
    /// Scale up explicitly with `App::with_boa_workers(n)`, `SVERUST_WORKERS`, or `--workers`.
    pub fn default_worker_count() -> usize {
        1
    }

    /// Number of currently live Boa worker threads (0 when idle or not yet started).
    pub fn active_workers(&self) -> usize {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .active_workers
    }

    fn ensure_started(&self) -> Result<mpsc::Sender<RenderJob>, SsrError> {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let (tx, rx) = match (guard.tx.as_ref(), guard.rx.as_ref()) {
            (Some(tx), Some(_)) if guard.active_workers >= self.worker_count => {
                return Ok(tx.clone());
            }
            (Some(tx), Some(rx)) => (tx.clone(), Arc::clone(rx)),
            _ => {
                let (tx, rx) = mpsc::channel::<RenderJob>();
                let rx = Arc::new(Mutex::new(rx));
                guard.tx = Some(tx.clone());
                guard.rx = Some(Arc::clone(&rx));
                guard.active_workers = 0;
                (tx, rx)
            }
        };

        let missing = self.worker_count.saturating_sub(guard.active_workers);
        let mut spawned = 0usize;
        let mut last_err = None;

        for offset in 0..missing {
            let idx = guard.active_workers + offset;
            let server_js = self.server_js;
            let rx = Arc::clone(&rx);
            let state = Arc::clone(&self.state);
            let idle_timeout = self.idle_timeout;
            let builder = thread::Builder::new()
                .name(format!("sverust-boa-{idx}"))
                .stack_size(SSR_STACK_SIZE);

            match builder.spawn(move || run_boa_worker(server_js, rx, state, idle_timeout)) {
                Ok(_) => spawned += 1,
                Err(e) => {
                    last_err = Some(e.to_string());
                    break;
                }
            }
        }

        guard.active_workers += spawned;
        if guard.active_workers == 0 {
            guard.tx = None;
            guard.rx = None;
            return Err(SsrError::Init(
                last_err.unwrap_or_else(|| "failed to spawn any SSR worker threads".into()),
            ));
        }

        Ok(tx)
    }

    pub async fn render(&self, request: &SsrRequest) -> Result<SsrOutput, SsrError> {
        let payload_json =
            serde_json::to_string(request).map_err(|e| SsrError::Render(e.to_string()))?;

        // Retry once if the last idle worker exited right as we grabbed its sender.
        let mut pending_payload = Some(payload_json);
        let mut reply_rx = None;
        for _ in 0..2 {
            let tx = self.ensure_started()?;
            let (reply_tx, rx) = oneshot::channel();
            let job = RenderJob {
                payload_json: pending_payload.take().expect("payload available"),
                reply: reply_tx,
            };
            match tx.send(job) {
                Ok(()) => {
                    reply_rx = Some(rx);
                    break;
                }
                Err(send_err) => {
                    pending_payload = Some(send_err.0.payload_json);
                }
            }
        }

        let Some(reply_rx) = reply_rx else {
            return Err(SsrError::Closed);
        };
        reply_rx.await.map_err(|_| SsrError::Closed)?
    }
}

/// Standalone one-shot render helper creating a fresh JS context on a dedicated SSR stack thread.
///
/// Useful for build scripts, tests, or custom hosts that do not hold an `SsrWorkerPool`.
/// `server_js` must define `globalThis.sverustRender(inputJson)`.
pub fn render(server_js: &str, request: &SsrRequest) -> Result<SsrOutput, SsrError> {
    let payload_json =
        serde_json::to_string(request).map_err(|e| SsrError::Render(e.to_string()))?;
    let js = server_js.to_string();
    let handle = thread::Builder::new()
        .name("sverust-render-once".into())
        .stack_size(SSR_STACK_SIZE)
        .spawn(move || eval_boa_once(&js, &payload_json))
        .map_err(|e| SsrError::Init(e.to_string()))?;
    handle
        .join()
        .map_err(|_| SsrError::Render("SSR render thread panicked".into()))?
}

#[cfg(feature = "boa")]
fn init_boa_context(server_js: &str) -> Result<boa_engine::Context, SsrError> {
    use boa_engine::{Context, Source};

    let mut ctx = Context::default();
    ctx.eval(Source::from_bytes(server_js.as_bytes()))
        .map_err(|e| SsrError::Init(e.to_string()))?;
    // Reclaim one-time parser/bootstrap allocations immediately after evaluating server.js.
    boa_engine::gc::force_collect();
    Ok(ctx)
}

#[cfg(feature = "boa")]
fn call_boa_render(ctx: &mut boa_engine::Context, payload_json: &str) -> Result<SsrOutput, SsrError> {
    use boa_engine::{JsValue, js_string};

    let global = ctx.global_object();
    let func = global
        .get(js_string!("sverustRender"), ctx)
        .map_err(|e| SsrError::Render(e.to_string()))?;
    let callable = func
        .as_callable()
        .ok_or_else(|| SsrError::Render("globalThis.sverustRender is missing".into()))?;
    let arg = JsValue::from(js_string!(payload_json));
    let ret = callable
        .call(&JsValue::undefined(), &[arg], ctx)
        .map_err(|e| SsrError::Render(e.to_string()))?;
    let ret_str = ret
        .to_string(ctx)
        .map_err(|e| SsrError::Render(e.to_string()))?
        .to_std_string_escaped();
    serde_json::from_str::<SsrOutput>(&ret_str)
        .map_err(|e| SsrError::Render(format!("invalid render payload: {e}")))
}

#[cfg(feature = "boa")]
fn eval_boa_once(server_js: &str, payload_json: &str) -> Result<SsrOutput, SsrError> {
    let mut ctx = init_boa_context(server_js)?;
    call_boa_render(&mut ctx, payload_json)
}

#[cfg(not(feature = "boa"))]
fn eval_boa_once(_server_js: &str, _payload_json: &str) -> Result<SsrOutput, SsrError> {
    Err(SsrError::Init(
        "no JS engine feature enabled (enable `boa`)".into(),
    ))
}

struct WorkerExitGuard {
    state: Arc<Mutex<PoolState>>,
    rx: Arc<Mutex<mpsc::Receiver<RenderJob>>>,
}

impl Drop for WorkerExitGuard {
    fn drop(&mut self) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.active_workers = guard.active_workers.saturating_sub(1);
        if guard.active_workers == 0
            && guard
                .rx
                .as_ref()
                .is_some_and(|current| Arc::ptr_eq(current, &self.rx))
        {
            guard.tx = None;
            guard.rx = None;
        }
    }
}

#[cfg(feature = "boa")]
fn run_boa_worker(
    server_js: &'static str,
    rx: Arc<Mutex<mpsc::Receiver<RenderJob>>>,
    state: Arc<Mutex<PoolState>>,
    idle_timeout: Duration,
) {
    let _exit_guard = WorkerExitGuard {
        state,
        rx: Arc::clone(&rx),
    };

    let mut ctx = match init_boa_context(server_js) {
        Ok(c) => c,
        Err(err) => {
            let msg = err.to_string();
            let guard = rx.lock().unwrap_or_else(|e| e.into_inner());
            while let Ok(job) = guard.try_recv() {
                let _ = job.reply.send(Err(SsrError::Init(msg.clone())));
            }
            return;
        }
    };

    loop {
        let recv = {
            let guard = rx.lock().unwrap_or_else(|e| e.into_inner());
            if idle_timeout.is_zero() {
                guard.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected)
            } else {
                guard.recv_timeout(idle_timeout)
            }
        };
        let job = match recv {
            Ok(job) => job,
            Err(mpsc::RecvTimeoutError::Timeout) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                break;
            }
        };
        let result = call_boa_render(&mut ctx, &job.payload_json);
        let _ = job.reply.send(result);
    }

    drop(ctx);
    boa_engine::gc::force_collect();
}

#[cfg(not(feature = "boa"))]
fn run_boa_worker(
    _server_js: &'static str,
    rx: Arc<Mutex<mpsc::Receiver<RenderJob>>>,
    state: Arc<Mutex<PoolState>>,
    _idle_timeout: Duration,
) {
    let _exit_guard = WorkerExitGuard {
        state,
        rx: Arc::clone(&rx),
    };
    while let Ok(job) = rx.lock().unwrap_or_else(|e| e.into_inner()).recv() {
        let _ = job.reply.send(Err(SsrError::Init(
            "no JS engine feature enabled (enable `boa`)".into(),
        )));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STUB_JS: &str = r#"
globalThis.sverustRender = function(raw) {
  const input = JSON.parse(raw);
  return JSON.stringify({ head: '', body: input.id });
};
"#;

    #[test]
    fn defaults_to_single_worker() {
        assert_eq!(SsrWorkerPool::default_worker_count(), 1);
    }

    #[tokio::test]
    async fn retires_idle_worker_and_respawns_on_next_request() {
        let pool = SsrWorkerPool::with_idle_timeout(STUB_JS, 1, Duration::from_millis(80));
        assert_eq!(pool.active_workers(), 0);

        let req = SsrRequest {
            id: "home".into(),
            props: serde_json::json!({}),
            meta: SsrMeta {
                path: "/".into(),
                locale: "en".into(),
                params: BTreeMap::new(),
            },
        };

        let out = pool.render(&req).await.unwrap();
        assert_eq!(out.body, "home");
        assert_eq!(pool.active_workers(), 1);

        tokio::time::sleep(Duration::from_millis(220)).await;
        assert_eq!(pool.active_workers(), 0);

        // Respawns transparently on the next dynamic request
        let out2 = pool.render(&req).await.unwrap();
        assert_eq!(out2.body, "home");
        assert_eq!(pool.active_workers(), 1);
    }
}
