use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use thiserror::Error;
use tokio::sync::oneshot;

use crate::SSR_STACK_SIZE;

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

/// Pure-Rust Boa worker pool holding one reused `boa_engine::Context` per worker thread.
///
/// Workers start lazily on the first dynamic render request so apps serving only
/// embedded static HTML avoid booting any JS engine at startup.
#[derive(Clone)]
pub struct SsrWorkerPool {
    server_js: &'static str,
    worker_count: usize,
    sender: Arc<Mutex<Option<mpsc::Sender<RenderJob>>>>,
}

impl SsrWorkerPool {
    pub fn new(server_js: &'static str, worker_count: usize) -> Self {
        Self {
            server_js,
            worker_count: worker_count.max(1),
            sender: Arc::new(Mutex::new(None)),
        }
    }

    pub fn default_worker_count() -> usize {
        thread::available_parallelism()
            .map(|n| n.get().clamp(1, 4))
            .unwrap_or(1)
    }

    fn ensure_started(&self) -> Result<mpsc::Sender<RenderJob>, SsrError> {
        let mut guard = self.sender.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(tx) = guard.as_ref() {
            return Ok(tx.clone());
        }

        let (tx, rx) = mpsc::channel::<RenderJob>();
        let rx = Arc::new(Mutex::new(rx));
        let mut spawned = 0usize;
        let mut last_err = None;

        for idx in 0..self.worker_count {
            let server_js = self.server_js;
            let rx = Arc::clone(&rx);
            let builder = thread::Builder::new()
                .name(format!("sverust-boa-{idx}"))
                .stack_size(SSR_STACK_SIZE);

            match builder.spawn(move || run_boa_worker(server_js, rx)) {
                Ok(_) => spawned += 1,
                Err(e) => {
                    last_err = Some(e.to_string());
                    break;
                }
            }
        }

        if spawned == 0 {
            return Err(SsrError::Init(
                last_err.unwrap_or_else(|| "failed to spawn any SSR worker threads".into()),
            ));
        }

        *guard = Some(tx.clone());
        Ok(tx)
    }

    pub async fn render(&self, request: &SsrRequest) -> Result<SsrOutput, SsrError> {
        let payload_json =
            serde_json::to_string(request).map_err(|e| SsrError::Render(e.to_string()))?;
        let tx = self.ensure_started()?;
        let (reply_tx, reply_rx) = oneshot::channel();
        tx.send(RenderJob {
            payload_json,
            reply: reply_tx,
        })
        .map_err(|_| SsrError::Closed)?;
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

#[cfg(feature = "boa")]
fn run_boa_worker(server_js: &'static str, rx: Arc<Mutex<mpsc::Receiver<RenderJob>>>) {
    let mut ctx = match init_boa_context(server_js) {
        Ok(c) => c,
        Err(err) => {
            let msg = err.to_string();
            while let Ok(job) = rx.lock().unwrap_or_else(|e| e.into_inner()).recv() {
                let _ = job.reply.send(Err(SsrError::Init(msg.clone())));
            }
            return;
        }
    };

    loop {
        let job = {
            let guard = rx.lock().unwrap_or_else(|e| e.into_inner());
            guard.recv()
        };
        let Ok(job) = job else {
            break;
        };
        let result = call_boa_render(&mut ctx, &job.payload_json);
        let _ = job.reply.send(result);
    }
}

#[cfg(not(feature = "boa"))]
fn run_boa_worker(_server_js: &'static str, rx: Arc<Mutex<mpsc::Receiver<RenderJob>>>) {
    while let Ok(job) = rx.lock().unwrap_or_else(|e| e.into_inner()).recv() {
        let _ = job.reply.send(Err(SsrError::Init(
            "no JS engine feature enabled (enable `boa`)".into(),
        )));
    }
}
