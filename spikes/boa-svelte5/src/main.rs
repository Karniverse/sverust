use boa_engine::{Context, Source, js_string};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const SERVER_BUNDLE: &str = include_str!("../dist/server.js");

fn eval_bundle(ctx: &mut Context) -> Result<(), String> {
    ctx.eval(Source::from_bytes(SERVER_BUNDLE.as_bytes()))
        .map(|_| ())
        .map_err(|e| format!("bundle eval failed: {e}"))
}

fn call_render(ctx: &mut Context, payload: &Value) -> Result<Value, String> {
    let input_json = serde_json::to_string(payload).map_err(|e| e.to_string())?;
    let global = ctx.global_object();
    let func = global
        .get(js_string!("sverustRender"), ctx)
        .map_err(|e| format!("get sverustRender failed: {e}"))?;
    let callable = func
        .as_callable()
        .ok_or_else(|| "sverustRender is not callable".to_string())?;
    let arg = boa_engine::JsValue::from(js_string!(input_json.as_str()));
    let ret = callable
        .call(&boa_engine::JsValue::undefined(), &[arg], ctx)
        .map_err(|e| format!("render call failed: {e}"))?;
    let ret_str = ret
        .to_string(ctx)
        .map_err(|e| format!("result to_string failed: {e}"))?
        .to_std_string_escaped();
    serde_json::from_str(&ret_str).map_err(|e| format!("json parse failed: {e}"))
}

fn call_probe(ctx: &mut Context) -> Result<Vec<Value>, String> {
    let global = ctx.global_object();
    let func = global
        .get(js_string!("sverustProbeBuiltins"), ctx)
        .map_err(|e| format!("get sverustProbeBuiltins failed: {e}"))?;
    let callable = func
        .as_callable()
        .ok_or_else(|| "sverustProbeBuiltins is not callable".to_string())?;
    let ret = callable
        .call(&boa_engine::JsValue::undefined(), &[], ctx)
        .map_err(|e| format!("probe call failed: {e}"))?;
    let ret_str = ret
        .to_string(ctx)
        .map_err(|e| format!("probe to_string failed: {e}"))?
        .to_std_string_escaped();
    serde_json::from_str(&ret_str).map_err(|e| format!("probe json parse failed: {e}"))
}

fn render_fresh(payload: &Value) -> Result<Value, String> {
    let mut ctx = Context::default();
    eval_bundle(&mut ctx)?;
    call_render(&mut ctx, payload)
}

fn percentile(sorted: &[Duration], pct: f64) -> Duration {
    if sorted.is_empty() {
        return Duration::ZERO;
    }
    let idx = ((sorted.len() as f64 - 1.0) * pct).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn report_stats(label: &str, samples: &mut [Duration], total: Duration) {
    samples.sort_unstable();
    let sum: Duration = samples.iter().copied().sum();
    let avg = sum / samples.len() as u32;
    let p50 = percentile(samples, 0.50);
    let p95 = percentile(samples, 0.95);
    let p99 = percentile(samples, 0.99);
    let rps = samples.len() as f64 / total.as_secs_f64();
    println!(
        "{label:<28} | n={:<4} | avg={:>8.3} ms | p50={:>8.3} ms | p95={:>8.3} ms | p99={:>8.3} ms | {:>9.1} req/s",
        samples.len(),
        avg.as_secs_f64() * 1000.0,
        p50.as_secs_f64() * 1000.0,
        p95.as_secs_f64() * 1000.0,
        p99.as_secs_f64() * 1000.0,
        rps,
    );
}

fn main() {
    println!("=== Sverust Day-1 Spike: Svelte 5 SSR inside boa_engine 0.22.0 ===");
    println!("Server bundle size: {} bytes", SERVER_BUNDLE.len());

    // 1. Cold worker startup (create Context + eval bundle)
    let t0 = Instant::now();
    let mut worker = Context::default();
    let ctx_init = t0.elapsed();
    let t1 = Instant::now();
    eval_bundle(&mut worker).expect("bundle eval into Boa worker failed");
    let bundle_eval = t1.elapsed();
    println!(
        "Cold startup: Context::default() = {:.3} ms | eval(server.js) = {:.3} ms | total = {:.3} ms",
        ctx_init.as_secs_f64() * 1000.0,
        bundle_eval.as_secs_f64() * 1000.0,
        (ctx_init + bundle_eval).as_secs_f64() * 1000.0,
    );

    // 2. Built-ins probe
    println!("\n=== JS Built-ins Available in Boa Context ===");
    match call_probe(&mut worker) {
        Ok(items) => {
            for item in items {
                let name = item["name"].as_str().unwrap_or("?");
                if item["ok"].as_bool() == Some(true) {
                    println!("  [OK]   {name:<20} -> {}", item["value"].as_str().unwrap_or(""));
                } else {
                    println!("  [MISS] {name:<20} -> {}", item["error"].as_str().unwrap_or(""));
                }
            }
        }
        Err(e) => println!("  Probe failed: {e}"),
    }

    // 3. Functional smoke tests (runes, snippets, {#each}, {#if}, <svelte:head>, layout, XSS escaping, Unicode)
    let home_payload = json!({
        "route": "home",
        "path": "/",
        "layoutTitle": "Sverust Forge",
        "props": {
            "greeting": "Welcome to Sverust 🔥",
            "count": 42,
            "requestId": "req-001",
            "items": (0..12).map(|i| json!({
                "id": i,
                "slug": format!("forge-part-{i}"),
                "title": format!("Component #{i}"),
                "summary": format!("Rendered in pure-Rust Boa without Node.js (item {i})."),
                "score": i * 10,
            })).collect::<Vec<_>>(),
        }
    });

    let xss_payload = json!({
        "route": "item",
        "path": "/items/xss",
        "layoutTitle": "Sverust",
        "props": {
            "slug": "xss-\"><script>alert(1)</script>",
            "title": "Escape <b>check</b> & \"quotes\"",
            "body": "<script>alert('xss')</script> & plain text 日本語",
            "tags": ["rust", "svelte5", "boa"],
        }
    });

    let empty_payload = json!({
        "route": "home",
        "path": "/",
        "layoutTitle": "Sverust",
        "props": {
            "greeting": "Empty List",
            "count": 0,
            "requestId": "req-empty",
            "items": [],
        }
    });

    let throw_payload = json!({
        "route": "item",
        "path": "/items/boom",
        "props": {
            "slug": "boom",
            "title": "Boom",
            "body": "Should fail",
            "throwOnRender": true,
        }
    });

    println!("\n=== Smoke Tests ===");
    let out_home = call_render(&mut worker, &home_payload).expect("home render failed");
    let body_home = out_home["body"].as_str().unwrap();
    let head_home = out_home["head"].as_str().unwrap();
    assert!(head_home.contains("<title>Welcome to Sverust 🔥 — Sverust</title>"), "missing title in head: {head_home}");
    assert!(head_home.contains("meta name=\"generator\" content=\"sverust\""), "missing layout meta in head: {head_home}");
    assert!(head_home.contains("Rendered 12 items (score 660)"), "derived meta mismatch: {head_home}");
    assert!(body_home.contains("Items: 12 | Score: 660 | Count: 42"), "derived body mismatch");
    assert!(body_home.contains("hot"), "expected derived badge 'hot' for score 660");
    assert!(body_home.contains("Open forge-part-11"), "missing snippet link");
    assert!(body_home.contains("req-001"), "missing requestId");
    assert_eq!(out_home["hasThen"].as_bool(), Some(false), "expected sync render result");
    println!("  [PASS] Home (layout + runes + $derived + #each + #snippet + svelte:head) | body={} B | head={} B", body_home.len(), head_home.len());
    println!("         result keys: {}", out_home["keys"]);

    let out_xss = call_render(&mut worker, &xss_payload).expect("xss render failed");
    let body_xss = out_xss["body"].as_str().unwrap();
    assert!(!body_xss.contains("<script>alert"), "XSS NOT ESCAPED in body: {body_xss}");
    assert!(body_xss.contains("&lt;script>alert(&#39;xss&#39;)&lt;/script>") || body_xss.contains("&lt;script>alert('xss')&lt;/script>"), "missing escaped script tag: {body_xss}");
    assert!(body_xss.contains("日本語"), "Unicode broken: {body_xss}");
    assert!(body_xss.contains("Tags (3): rust, svelte5, boa"), "derived tags broken: {body_xss}");
    println!("  [PASS] XSS escaping + Unicode + dynamic attrs | body={} B", body_xss.len());

    let out_empty = call_render(&mut worker, &empty_payload).expect("empty render failed");
    let body_empty = out_empty["body"].as_str().unwrap();
    assert!(body_empty.contains("No items yet."), "missing empty branch");
    assert!(!body_empty.contains("req-001"), "leaked previous requestId into empty render!");
    println!("  [PASS] Empty {{#if}} branch + no prop leakage from prior request");

    let err_res = call_render(&mut worker, &throw_payload);
    assert!(err_res.is_err(), "expected throwOnRender to return Err");
    println!("  [PASS] Render error caught cleanly: {}", err_res.unwrap_err());

    let after_err = call_render(&mut worker, &empty_payload).expect("worker broken after thrown error!");
    assert_eq!(after_err["body"].as_str().unwrap(), body_empty, "worker output corrupted after thrown error!");
    println!("  [PASS] Worker recovered cleanly with identical output after thrown error");
    println!("  [INFO] Module-level renderCount on worker after 5 calls: {}", after_err["renderCount"]);

    let out_fresh = render_fresh(&home_payload).expect("fresh render failed");
    assert_eq!(out_fresh["body"], out_home["body"], "fresh vs worker body mismatch");
    assert_eq!(out_fresh["head"], out_home["head"], "fresh vs worker head mismatch");
    println!("  [PASS] Fresh context matches worker output byte-for-byte");

    // Check layout=false too
    let no_layout = json!({
        "route": "item",
        "layout": false,
        "props": {
            "slug": "raw",
            "title": "Raw",
            "body": "No layout",
            "tags": [],
        }
    });
    let out_raw = call_render(&mut worker, &no_layout).expect("no-layout render failed");
    assert!(!out_raw["body"].as_str().unwrap().contains("class=\"shell\""), "layout leaked when disabled");
    println!("  [PASS] layout=false renders standalone component cleanly");

    // 4. Benchmark: Fresh Context per request vs Reused Worker Context
    println!("\n=== Benchmark (Home page, 12 Card components with snippets) ===");
    // Warm up
    for _ in 0..5 {
        let _ = call_render(&mut worker, &home_payload).unwrap();
    }

    let fresh_iters = 50;
    let mut fresh_samples = Vec::with_capacity(fresh_iters);
    let fresh_start = Instant::now();
    for i in 0..fresh_iters {
        let mut p = home_payload.clone();
        p["props"]["requestId"] = json!(format!("fresh-{i}"));
        let t = Instant::now();
        let out = render_fresh(&p).unwrap();
        assert!(out["body"].as_str().unwrap().contains(&format!("fresh-{i}")));
        fresh_samples.push(t.elapsed());
    }
    let fresh_total = fresh_start.elapsed();
    report_stats("Mode A: fresh Context+eval", &mut fresh_samples, fresh_total);

    let worker_iters = 500;
    let mut worker_samples = Vec::with_capacity(worker_iters);
    let worker_start = Instant::now();
    for i in 0..worker_iters {
        let mut p = home_payload.clone();
        p["props"]["requestId"] = json!(format!("worker-{i}"));
        let t = Instant::now();
        let out = call_render(&mut worker, &p).unwrap();
        assert!(out["body"].as_str().unwrap().contains(&format!("worker-{i}")));
        worker_samples.push(t.elapsed());
    }
    let worker_total = worker_start.elapsed();
    report_stats("Mode B: reused worker Context", &mut worker_samples, worker_total);

    // 5. Print tiny sample of rendered HTML head + body start so we can inspect Svelte 5 hydration markers
    println!("\n=== Sample Rendered Output (truncated) ===");
    println!("HEAD: {}", head_home);
    let preview: String = body_home.chars().take(400).collect();
    println!("BODY[0..400]: {}", preview);
}
