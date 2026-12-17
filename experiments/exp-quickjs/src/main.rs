// SPDX-License-Identifier: GPL-3.0-only
//! ADR 005 experiment: can QuickJS (rquickjs) evaluate 1000 expressions per frame
//! within the 4 ms budget for 1000 `wiggle` expressions (docs/ARCHITECTURE.md)?
//!
//! Every expression is distinct source text (different frequency, amplitude, seed),
//! like 1000 layers each with its own expression. `wiggle` is implemented in JS
//! (value noise), so this measures the slow path; docs/ROADMAP.md phase 8 adds a Rust fast path.
//!
//! Variants:
//!   eval     re-parse and run each expression's source every frame (no caching)
//!   compiled compile each expression once into a function, call it every frame
//!   batched  one JS call per frame that runs all 1000 compiled functions
//! Plus the safety checks from docs/ARCHITECTURE.md: memory limit and interrupt of `while(true){}`.
//!
//! Run: `cargo run -p exp-quickjs --release`

use rquickjs::{Context, Function, Runtime};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

const N: usize = 1000;
const FRAMES: usize = 240;

const PRELUDE: &str = r#"
function hash(n) { n = Math.sin(n * 127.1) * 43758.5453; return n - Math.floor(n); }
function noise(x, seed) {
  const i = Math.floor(x), f = x - i, u = f * f * (3 - 2 * f);
  return (hash(i + seed * 57.0) * (1 - u) + hash(i + 1 + seed * 57.0) * u) * 2 - 1;
}
function wiggle(freq, amp, value, seed) {
  // 2 octaves, 2 dimensions, like wiggle(freq, amp) on a 2D position.
  const t = time * freq;
  return [value[0] + amp * (noise(t, seed) + 0.5 * noise(t * 2, seed + 13)) / 1.5,
          value[1] + amp * (noise(t, seed + 7) + 0.5 * noise(t * 2, seed + 29)) / 1.5];
}
var time = 0;
"#;

fn source(i: usize) -> String {
    format!(
        "wiggle({}, {}, [960, 540], {i})",
        1.0 + (i % 9) as f64 * 0.5,
        10 + i % 50
    )
}

fn stats(mut v: Vec<f64>) -> (f64, f64) {
    v.sort_by(f64::total_cmp);
    (v[v.len() / 2], v[((v.len() - 1) as f64 * 0.99) as usize])
}

fn main() -> rquickjs::Result<()> {
    let rt = Runtime::new()?;
    rt.set_memory_limit(64 * 1024 * 1024);
    let deadline = Arc::new(AtomicU64::new(u64::MAX));
    let start = Instant::now();
    {
        let deadline = deadline.clone();
        rt.set_interrupt_handler(Some(Box::new(move || {
            start.elapsed().as_nanos() as u64 > deadline.load(Ordering::Relaxed)
        })));
    }
    let ctx = Context::full(&rt)?;
    ctx.with(|ctx| -> rquickjs::Result<()> {
        ctx.eval::<(), _>(PRELUDE)?;
        let globals = ctx.globals();
        let sources: Vec<String> = (0..N).map(source).collect();

        // eval
        let mut eval_ms = Vec::new();
        for f in 0..FRAMES / 4 {
            globals.set("time", f as f64 / 30.0)?;
            let t = Instant::now();
            let mut acc = 0.0;
            for s in &sources {
                let v: Vec<f64> = ctx.eval(s.as_str())?;
                acc += v[0];
            }
            std::hint::black_box(acc);
            eval_ms.push(t.elapsed().as_secs_f64() * 1e3);
        }

        // compiled
        let funcs: Vec<Function<'_>> = sources
            .iter()
            .map(|s| ctx.eval::<Function<'_>, _>(format!("(function() {{ return {s}; }})")))
            .collect::<rquickjs::Result<_>>()?;
        let mut comp_ms = Vec::new();
        for f in 0..FRAMES {
            globals.set("time", f as f64 / 30.0)?;
            let t = Instant::now();
            let mut acc = 0.0;
            for func in &funcs {
                let v: Vec<f64> = func.call(())?;
                acc += v[0];
            }
            std::hint::black_box(acc);
            comp_ms.push(t.elapsed().as_secs_f64() * 1e3);
        }

        // batched: one call into JS per frame
        let all: String = sources.iter().map(|s| format!("function() {{ return {s}; }}")).collect::<Vec<_>>().join(",");
        let batch: Function<'_> = ctx.eval(format!(
            "(function() {{ const fs = [{all}]; const out = new Float64Array({N} * 2);
               return function(t) {{ time = t; for (let i = 0; i < fs.length; i++) {{ const v = fs[i](); out[2*i] = v[0]; out[2*i+1] = v[1]; }} return out.length; }}; }})()"
        ))?;
        let mut batch_ms = Vec::new();
        for f in 0..FRAMES {
            let t = Instant::now();
            let n: usize = batch.call((f as f64 / 30.0,))?;
            std::hint::black_box(n);
            batch_ms.push(t.elapsed().as_secs_f64() * 1e3);
        }

        println!("{N} distinct wiggle expressions per frame (ms per frame):");
        for (name, v) in [("eval", eval_ms), ("compiled", comp_ms), ("batched", batch_ms)] {
            let (p50, p99) = stats(v);
            println!("  {name:<9} p50 {p50:>7.3}   p99 {p99:>7.3}");
        }

        // Determinism: same time -> same value.
        globals.set("time", 1.234)?;
        let a: Vec<f64> = funcs[5].call(())?;
        let b: Vec<f64> = funcs[5].call(())?;
        println!("deterministic at equal time: {}", a == b);
        Ok(())
    })?;

    // Interrupt: while(true){} must stop at the time limit.
    ctx.with(|ctx| {
        let t = Instant::now();
        deadline.store(
            start.elapsed().as_nanos() as u64 + 50_000_000,
            Ordering::Relaxed,
        );
        let r = ctx.eval::<(), _>("while(true){}");
        deadline.store(u64::MAX, Ordering::Relaxed);
        println!(
            "while(true){{}} with a 50 ms limit: stopped after {:.1} ms, interrupted = {}",
            t.elapsed().as_secs_f64() * 1e3,
            r.is_err()
        );
    });

    // Memory limit: a runaway allocation must fail, not take the process down.
    ctx.with(|ctx| {
        let r = ctx.eval::<(), _>("let a = []; while (true) a.push(new Array(1e5).fill(1));");
        println!(
            "allocation past the 64 MB limit fails cleanly: {}",
            r.is_err()
        );
    });
    rt.run_gc();
    Ok(())
}
