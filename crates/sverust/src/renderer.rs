use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock, mpsc};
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
    sender: Arc<OnceLock<mpsc::Sender<RenderJob>>>,
}

impl SsrWorkerPool {
    pub fn new(server_js: &'static str, worker_count: usize) -> Self {
        Self {
            server_js,
            worker_count: worker_count.max(1),
            sender: Arc::new(OnceLock::new()),
        }
    }

    pub fn default_worker_count() -> usize {
        thread::available_parallelism()
            .map(|n| n.get().clamp(1, 4))
            .unwrap_or(1)
    }

    fn ensure_started(&self) -> Result<&mpsc::Sender<RenderJob>, SsrError> {
        if let Some(tx) = self.sender.get() {
            return Ok(tx);
        }

        // Synchronize initialization so concurrent first requests spawn one pool.
        let mut init_err = None;
        let tx = self.sender.get_or_init(|| {
            let (tx, rx) = mpsc::channel::<RenderJob>();
            let rx = Arc::new(Mutex::new(rx));

            for idx in 0..self.worker_count {
                let server_js = self.server_js;
                let rx = Arc::clone(&rx);
                let builder = thread::Builder::new()
                    .name(format!("sverust-boa-{idx}"))
                    .stack_size(SSR_STACK_SIZE);

                if let Err(e) = builder.spawn(move || run_boa_worker(server_js, rx)) {
                    init_err = Some(e.to_string());
                    break;
                }
            }
            tx
        });

        if let Some(e) = init_err {
            return Err(SsrError::Init(e));
        }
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

#[cfg(feature = "boa")]
fn run_boa_worker(server_js: &'static str, rx: Arc<Mutex<mpsc::Receiver<RenderJob>>>) {
    use boa_engine::{Context, JsValue, Source, js_string};

    let init = (|| -> Result<Context, SsrError> {
        let mut ctx = Context::default();
        ctx.eval(Source::from_bytes(server_js.as_bytes()))
            .map_err(|e| SsrError::Init(e.to_string()))?;
        Ok(ctx)
    })();

    let mut ctx = match init {
        Ok(c) => c,
        Err(err) => {
            // Drain queued jobs with the initialization error so callers do not hang.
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

        let result = (|| -> Result<SsrOutput, SsrError> {
            let global = ctx.global_object();
            let func = global
                .get(js_string!("sverustRender"), &mut ctx)
                .map_err(|e| SsrError::Render(e.to_string()))?;
            let callable = func
                .as_callable()
                .ok_or_else(|| SsrError::Render("globalThis.sverustRender is missing".into()))?;
            let arg = JsValue::from(js_string!(job.payload_json.as_str()));
            let ret = callable
                .call(&JsValue::undefined(), &[arg], &mut ctx)
                .map_err(|e| SsrError::Render(e.to_string()))?;
            let ret_str = ret
                .to_string(&mut ctx)
                .map_err(|e| SsrError::Render(e.to_string()))?
                .to_std_string_escaped();
            serde_json::from_str::<SsrOutput>(&ret_str)
                .map_err(|e| SsrError::Render(format!("invalid render payload: {e}")))
        })();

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
