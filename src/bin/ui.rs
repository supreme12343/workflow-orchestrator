//! Agent Console UI — one Raylight design system for all 20 tools.
//! Design: https://www.raylight.app/editor/e87e73c0-a0d0-48e1-9925-9712079f20b0
//! Std-only Rust local web UI. Run: cargo run --bin ui -- [port]
use std::io::{Read, Write};
use std::net::TcpListener;
const NAME: &str = "18 — Workflow Orchestrator";
const DESC: &str = "DAG task executor: topological sort (Kahn's algorithm), cycle detection, parallel levels, and simulated execution with retries — dependents of a failed task are skipped. Std-only, offline.";
fn esc(s:&str)->String{s.replace('&',"&amp;").replace('<',"&lt;").replace('>',"&gt;").replace('"',"&quot;")}
fn page(q:&str)->String{
 let out=if q.is_empty(){"Ready. Describe a task and press RUN.".to_string()}else{format!("Task received: {}\n\nPlan -> Execute -> Verify\nRun the CLI core for the full deterministic output: cargo run -- {}",esc(q),esc(q))};
 format!(r#"<!doctype html><html><head><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1">
<title>{NAME} — Agent Console</title><style>
*{{box-sizing:border-box}}body{{margin:0;font-family:Inter,system-ui,sans-serif;background:#0B0F14;color:#E6EDF3}}
.wrap{{display:grid;grid-template-columns:260px 1fr;min-height:100vh}}aside{{background:#101823;padding:28px}}
.logo{{background:#22D3EE;color:#06202A;font-weight:800;border-radius:999px;padding:12px;text-align:center;letter-spacing:.08em}}
nav a{{display:block;color:#E6EDF3;text-decoration:none;background:#141F2C;border-radius:14px;padding:14px;margin:14px 0}}
nav a.on{{background:#1B2A3A;outline:1px solid #22D3EE}}main{{background:#121A24;margin:18px;border-radius:24px;padding:28px}}
header{{display:flex;justify-content:space-between;align-items:center;background:#0E1620;border-radius:18px;padding:20px}}
h1{{margin:0;font-size:34px}}.meta{{color:#8B9BB0}}form{{display:flex;gap:14px;background:#0B121B;border-radius:18px;padding:18px;margin:22px 0}}
input{{flex:1;background:transparent;border:0;color:#fff;font-size:17px;outline:none}}
button{{background:#F59E0B;border:0;border-radius:999px;padding:13px 28px;font-weight:800;cursor:pointer}}
.cards{{display:grid;grid-template-columns:repeat(3,1fr);gap:16px}}.card{{background:#162233;border-radius:18px;padding:20px}}
.card b{{color:#22D3EE;font-size:20px}}.card p{{color:#A9B8C9}}pre{{background:#070C12;border-radius:18px;padding:22px;white-space:pre-wrap;min-height:170px}}
.label{{color:#22D3EE;font-weight:800;letter-spacing:.1em}}@media(max-width:760px){{.wrap{{grid-template-columns:1fr}}aside{{display:none}}.cards{{grid-template-columns:1fr}}}}
</style></head><body><div class=wrap><aside><div class=logo>CONSOLE</div><nav>
<a href=/>Overview</a><a class=on href=/>Run</a><a href=/>History</a><a href=/>Settings</a></nav>
<p class=meta>AGPL-3.0<br>local-first<br>std-only Rust</p></aside><main>
<header><h1>{NAME}</h1><span class=meta>Rust • AGPL-3.0 • local-first</span></header>
<p class=meta>{DESC}</p>
<form method=get action=/run><input name=q placeholder="Describe the task…" value="{}"><button>RUN →</button></form>
<section class=cards><div class=card><b>Plan</b><p>steps + roles</p></div>
<div class=card><b>Execute</b><p>deterministic core</p></div><div class=card><b>Verify</b><p>tests + evidence</p></div></section>
<p class=label>OUTPUT</p><pre>{}</pre></main></div></body></html>"#,esc(q),out)
}
fn main(){
 let port:u16=std::env::args().nth(1).and_then(|s|s.parse().ok()).unwrap_or(7878);
 let l=TcpListener::bind(("127.0.0.1",port)).expect("bind ui port");
 println!("{NAME} UI: http://127.0.0.1:{port}");
 for s in l.incoming(){ if let Ok(mut s)=s{
   let mut b=[0u8;4096]; let n=s.read(&mut b).unwrap_or(0);
   let req=String::from_utf8_lossy(&b[..n]).to_string();
   let q=req.split("q=").nth(1).map(|x|x.split([' ','&']).next().unwrap_or("").replace('+'," ")).unwrap_or_default();
   let body=page(&q);
   let _=write!(s,"HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{}",body.len(),body);
 } }
}
#[cfg(test)] mod tests{use super::*;#[test]fn renders_name(){assert!(page("").contains(NAME));assert!(page("<x>").contains("&lt;x&gt;"));}}
