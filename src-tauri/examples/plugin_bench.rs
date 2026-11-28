//! Plugin test bench: installs store plugins into a scratch data folder and checks that they
//! really work in Deckless â€” download + install, start (incl. the automatic Node.js
//! download), registration, drawing their buttons, surviving key presses, and that their
//! Property Inspectors load and connect. HTML plugins and inspectors run in headless Edge.
//!
//!   cargo run --release --example plugin_bench -- [catalog | <candidates.json>] [--only a,b]
//!
//! Safety: nothing opens on screen (openUrl is recorded, Edge runs headless), and actions
//! whose name suggests a side effect on this PC (typing, windows, audio, power, media,
//! launching, setupâ€¦) are only shown, never pressed. Writes `plugin-bench-report.json`.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use deckless_lib::sdk_host::manifest::{Manifest, Runtime};
use deckless_lib::sdk_host::messages::{self, Instance};
use deckless_lib::sdk_host::{protocol, Host, PluginStatus};
use deckless_lib::store::{self, StoreEntry};
use serde::Serialize;
use serde_json::{json, Value};

const EDGE: &str = r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe";
// Matched against the action UUID and its (possibly translated) name. Launching apps and
// opening windows is risky too: a German-named "Steam starten" once slipped through.
const RISKY: &[&str] = &[
    "open",
    "start",
    "öffnen",
    "starten",
    "app",
    "steam",
    "discord",
    "spotify",
    "teams",
    "zoom",
    "game",
    "store",
    "shop",
    "library",
    "friends",
    "download",
    "bigpicture",
    "screen",
    "bildschirm",
    "close",
    "kill",
    "quit",
    "exit",
    "shutdown",
    "restart",
    "reboot",
    "sleep",
    "hibernate",
    "lock",
    "logoff",
    "logout",
    "signout",
    "minimi",
    "maximi",
    "window",
    "move",
    "resize",
    "focus",
    "type",
    "text",
    "keystroke",
    "key",
    "hotkey",
    "shortcut",
    "mute",
    "deafen",
    "volume",
    "audio",
    "sound",
    "output",
    "device",
    "mic",
    "camera",
    "leave",
    "hang",
    "clipboard",
    "paste",
    "delete",
    "remove",
    "launch",
    "run",
    "exec",
    "command",
    "power",
    "media",
    "play",
    "pause",
    "next",
    "prev",
    "skip",
    "setup",
    "brightness",
    "send",
    "post",
];

#[derive(Debug, Default, Serialize)]
struct Report {
    id: String,
    name: String,
    runtime: String,
    verdict: String,
    problems: Vec<String>,
    install_s: f64,
    register_s: Option<f64>,
    actions: usize,
    drawn: usize,
    pressed: Vec<String>,
    skipped: Vec<String>,
    inspectors_ok: usize,
    inspectors_tried: usize,
    opened_urls: Vec<String>,
    log_errors: Vec<String>,
}

fn risky(a: &str) -> bool {
    let a = a.to_lowercase().replace([' ', '-', '_'], "");
    RISKY.iter().any(|w| a.contains(w))
}

/// Serves plugin files like the app's `deckplugin://` scheme, for headless Edge
/// (`plugin_bench_serve.mjs`, run with the Node.js on PATH). Returns the port.
fn start_server(plugins: &Path) -> (u16, Child) {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/plugin_bench_serve.mjs");
    let node = deckless_lib::sdk_host::find_node().expect("Node.js on PATH for the file server");
    let mut child = Command::new(node)
        .arg(script)
        .arg(plugins)
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("start the file server");
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let port = line
        .trim()
        .trim_start_matches("port ")
        .parse()
        .expect("server port");
    (port, child)
}

fn local(url: &str, port: u16) -> String {
    url.replace(
        "http://deckplugin.localhost",
        &format!("http://127.0.0.1:{port}"),
    )
}

/// Headless Edge with a DevTools connection that records console messages and
/// JavaScript exceptions of the page (attached before navigating, so load errors count).
struct Edge {
    child: Child,
    console: Arc<Mutex<Vec<String>>>,
}

/// Minimal GET for the DevTools endpoint. It keeps connections open, so the body is read
/// by Content-Length (with a timeout), not until the server closes.
fn http_get(port: u16, path: &str) -> Option<String> {
    let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    write!(
        s,
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    )
    .ok()?;
    let mut reader = BufReader::new(s);
    let mut len = 0usize;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).ok()? == 0 {
            return None;
        }
        if line == "\r\n" {
            break;
        }
        if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
            len = v.trim().parse().ok()?;
        }
    }
    let mut body = vec![0u8; len];
    reader.read_exact(&mut body).ok()?;
    String::from_utf8(body).ok()
}

fn cdp_text(v: &Value) -> Option<String> {
    let method = v["method"].as_str()?;
    let p = &v["params"];
    match method {
        "Runtime.consoleAPICalled" => {
            let kind = p["type"].as_str().unwrap_or("log");
            let args: Vec<String> = p["args"]
                .as_array()?
                .iter()
                .map(|a| {
                    a["value"]
                        .as_str()
                        .map(String::from)
                        .or_else(|| a["description"].as_str().map(String::from))
                        .unwrap_or_else(|| a["value"].to_string())
                })
                .collect();
            Some(format!("console.{kind}: {}", args.join(" ")))
        }
        "Runtime.exceptionThrown" => {
            let d = &p["exceptionDetails"];
            let msg = d["exception"]["description"]
                .as_str()
                .or(d["text"].as_str())
                .unwrap_or("exception");
            Some(format!("EXCEPTION: {msg}"))
        }
        "Log.entryAdded" => {
            let e = &p["entry"];
            Some(format!(
                "{}: {} {}",
                e["level"].as_str().unwrap_or(""),
                e["text"].as_str().unwrap_or(""),
                e["url"].as_str().unwrap_or("")
            ))
        }
        _ => None,
    }
}

impl Edge {
    /// `name` labels the console log; every launch gets a fresh profile, because Edge hands
    /// a URL to an instance that still runs (or is shutting down) with the same profile.
    fn open(url: &str, name: &Path) -> Option<Edge> {
        use tokio_tungstenite::tungstenite::{connect, Message};
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let profile = name.with_file_name(format!("edge-profile-{}-{n}", std::process::id()));
        let log = name.with_extension("console.log");
        let child = Command::new(EDGE)
            .args([
                "--headless=new",
                "--disable-gpu",
                "--no-first-run",
                "--no-default-browser-check",
                "--disable-extensions",
                "--remote-debugging-port=0",
                &format!("--user-data-dir={}", profile.display()),
                url,
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| eprintln!("   bench: cannot start Edge: {e}"))
            .ok()?;
        let console = Arc::new(Mutex::new(Vec::new()));
        let edge = Edge {
            child,
            console: console.clone(),
        };
        // Edge writes the DevTools port into the profile once it listens.
        let port_file = profile.join("DevToolsActivePort");
        let mut port = None;
        for _ in 0..300 {
            if let Some(p) = std::fs::read_to_string(&port_file)
                .ok()
                .and_then(|t| t.lines().next()?.trim().parse::<u16>().ok())
            {
                port = Some(p);
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        // The tab with our page (Edge may also show its own pages).
        let find = |p: u16| -> Option<String> {
            let list: Value = serde_json::from_str(&http_get(p, "/json/list")?).ok()?;
            list.as_array()?.iter().find(|t| {
                t["type"] == "page" && t["url"].as_str().is_some_and(|u| u.contains("127.0.0.1"))
            })?["webSocketDebuggerUrl"]
                .as_str()
                .map(String::from)
        };
        let mut ws = None;
        if let Some(p) = port {
            for _ in 0..50 {
                ws = find(p);
                if ws.is_some() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        let Some(ws) = ws else {
            eprintln!("   bench: no DevTools endpoint (port {port:?})");
            console
                .lock()
                .unwrap()
                .push("bench: no DevTools connection".into());
            return Some(edge);
        };
        std::thread::spawn(move || {
            let mut sock = match connect(ws.as_str()) {
                Ok((s, _)) => s,
                Err(e) => {
                    eprintln!("   bench: DevTools connection failed: {e}");
                    return;
                }
            };
            // Log.enable also reports entries logged before we attached.
            for (id, m) in [(1, "Runtime.enable"), (2, "Log.enable")] {
                let msg = json!({ "id": id, "method": m }).to_string();
                if sock.send(Message::Text(msg.into())).is_err() {
                    return;
                }
            }
            let mut lines = Vec::new();
            while let Ok(msg) = sock.read() {
                let Message::Text(t) = msg else { continue };
                let Some(line) = serde_json::from_str::<Value>(&t)
                    .ok()
                    .as_ref()
                    .and_then(cdp_text)
                else {
                    continue;
                };
                let line: String = line.chars().take(300).collect();
                lines.push(line.clone());
                let _ = std::fs::write(&log, lines.join("\n"));
                let mut c = console.lock().unwrap();
                if c.len() < 200 {
                    c.push(line);
                }
            }
        });
        Some(edge)
    }

    /// Errors the page logged so far.
    fn problems(&self) -> Vec<String> {
        self.console
            .lock()
            .unwrap()
            .iter()
            .filter(|l| {
                let l = l.to_lowercase();
                l.starts_with("exception")
                    || l.starts_with("error")
                    || l.starts_with("console.error")
                    || l.starts_with("bench:")
            })
            .take(5)
            .cloned()
            .collect()
    }
}
impl Drop for Edge {
    fn drop(&mut self) {
        let _ = Command::new("taskkill")
            .args(["/PID", &self.child.id().to_string(), "/T", "/F"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

/// A button image the overlay can show: a data URL whose bytes really are an image.
fn image_ok(url: &str) -> bool {
    use base64::Engine;
    let Some((head, data)) = url.split_once(',') else {
        return false;
    };
    if !head.starts_with("data:image/") {
        return false;
    }
    let bytes = if head.ends_with(";base64") {
        match base64::engine::general_purpose::STANDARD.decode(data.trim()) {
            Ok(b) => b,
            Err(_) => return false,
        }
    } else {
        data.as_bytes().to_vec()
    };
    let text = String::from_utf8_lossy(&bytes[..bytes.len().min(256)]).to_lowercase();
    bytes.starts_with(&[0x89, b'P', b'N', b'G'])
        || bytes.starts_with(&[0xFF, 0xD8])
        || bytes.starts_with(b"GIF8")
        || bytes.starts_with(b"RIFF")
        || text.contains("<svg")
}

fn wait(limit: Duration, mut cond: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < limit {
        if cond() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    cond()
}

fn failed(host: &Host, uuid: &str) -> Option<String> {
    match host.status(uuid) {
        Some(PluginStatus::Error(e)) => Some(format!("error: {e}")),
        Some(PluginStatus::RuntimeFailed(e)) => Some(format!("Node.js: {e}")),
        Some(PluginStatus::Incompatible(e)) => Some(format!("incompatible: {e}")),
        _ => None,
    }
}

fn log_errors(logs: &Path, uuid: &str) -> Vec<String> {
    let mut text = String::new();
    if let Ok(mut f) = std::fs::File::open(logs.join(format!("plugin-{uuid}.log"))) {
        let _ = f.read_to_string(&mut text);
    }
    text.lines()
        .filter(|l| {
            let l = l.to_lowercase();
            (l.contains("error") || l.contains("exception") || l.contains("err_"))
                && !l.contains("errorhandler")
        })
        .map(|l| l.chars().take(240).collect())
        .take(8)
        .collect()
}

fn test_plugin(
    host: &Arc<Host>,
    base: &Path,
    srv: u16,
    entry: &StoreEntry,
    urls: &Arc<Mutex<Vec<String>>>,
) -> Report {
    let mut r = Report {
        id: entry.id.clone(),
        name: entry.name.clone(),
        runtime: entry.runtime.clone(),
        ..Default::default()
    };
    urls.lock().unwrap().clear();
    let t = Instant::now();
    let info = match store::install_with(host, entry) {
        Ok(i) => i,
        Err(e) => {
            r.verdict = "FAIL".into();
            r.problems.push(format!("install: {e:#}"));
            return r;
        }
    };
    r.install_s = t.elapsed().as_secs_f64();
    let uuid = info.uuid.clone();
    let dir = host.plugins_dir().join(format!("{uuid}.sdPlugin"));
    let mut edges: Vec<Edge> = Vec::new();
    let mut html = false;

    // HTML plugins: the app runs them in a hidden webview; here headless Edge.
    if let Ok(m) = Manifest::load(&dir) {
        if let Some(Runtime::Html { page }) = m.runtime() {
            html = true;
            let info_json = messages::info_json(&uuid, &m.version, "en", 8, 4).to_string();
            let connect = json!({
                "port": host.port(), "uuid": uuid, "event": "registerPlugin", "info": info_json,
            });
            let url = local(&protocol::page_url(&uuid, &page, &connect), srv);
            if let Some(e) = Edge::open(&url, &base.join("edge-plugin")) {
                edges.push(e);
            }
        }
    }

    let t = Instant::now();
    // (Without a window system the host marks HTML plugins as failed; Edge connects them.)
    wait(Duration::from_secs(240), || {
        host.is_connected(&uuid) || (!html && failed(host, &uuid).is_some())
    });
    if !host.is_connected(&uuid) {
        r.verdict = "FAIL".into();
        r.problems.push(
            failed(host, &uuid)
                .unwrap_or_else(|| format!("did not connect ({:?})", host.status(&uuid))),
        );
        for e in &edges {
            r.problems.extend(e.problems());
        }
        r.log_errors = log_errors(&base.join("logs"), &uuid);
        drop(edges);
        let _ = host.uninstall(&uuid);
        return r;
    }
    r.register_s = Some(t.elapsed().as_secs_f64());

    // Show every key action on a virtual 8-column deck.
    let actions: Vec<_> = info.actions.iter().filter(|a| a.supported).collect();
    r.actions = actions.len();
    let rows = actions.len().div_ceil(8).clamp(1, 8) as u8;
    let ctx = |i: usize| format!("bench-{}-{i}", entry.id);
    let list: Vec<(String, Instance)> = actions
        .iter()
        .enumerate()
        .map(|(i, a)| {
            (
                uuid.clone(),
                Instance {
                    action: a.uuid.clone(),
                    context: ctx(i),
                    column: (i % 8) as u8,
                    row: (i / 8) as u8,
                    state: 0,
                    settings: Value::Null,
                },
            )
        })
        .collect();
    host.set_visible(list, (8, rows));
    std::thread::sleep(Duration::from_secs(4));
    r.drawn = (0..actions.len())
        .filter(|i| {
            host.runtime_visual(&ctx(*i))
                .is_some_and(|(t, img, _)| t.is_some() || img.is_some())
        })
        .count();

    let broken: Vec<String> = (0..actions.len())
        .filter_map(|i| {
            let img = host.runtime_visual(&ctx(i))?.1?;
            (!image_ok(&img)).then(|| actions[i].name.clone())
        })
        .collect();
    if !broken.is_empty() {
        r.problems
            .push(format!("broken button images: {}", broken.join(", ")));
    }
    if std::env::var("BENCH_VERBOSE").is_ok() {
        for (i, a) in actions.iter().enumerate() {
            if let Some((t, img, st)) = host.runtime_visual(&ctx(i)) {
                let img: Option<String> = img.map(|s| s.chars().take(70).collect());
                eprintln!("   [{}] title={t:?} state={st} image={img:?}", a.name);
            }
        }
    }
    for (i, a) in actions.iter().enumerate() {
        // BENCH_FORCE=<name,...> presses these actions even though they look risky.
        let forced = std::env::var("BENCH_FORCE")
            .unwrap_or_default()
            .split(',')
            .any(|f| !f.is_empty() && a.name.eq_ignore_ascii_case(f));
        // BENCH_ONLY_FORCED=1 presses nothing but the BENCH_FORCE actions.
        let only_forced = std::env::var("BENCH_ONLY_FORCED").is_ok();
        if !forced && (only_forced || risky(&a.uuid) || risky(&a.name)) {
            r.skipped.push(a.name.clone());
            continue;
        }
        // What the key shows: state, title and a short fingerprint of the image.
        let look = || {
            host.runtime_visual(&ctx(i)).map(|(t, img, st)| {
                let img = img.unwrap_or_default();
                let tail: String = img.chars().rev().take(10).collect();
                format!("state={st} title={t:?} image={}:{tail}", img.len())
            })
        };
        let before = look();
        let press = || {
            host.press(&uuid, &a.uuid, &ctx(i), ((i % 8) as u8, (i / 8) as u8))
                .err()
                .map(|e| format!("press {}: {e:#}", a.name))
        };
        r.problems.extend(press());
        r.pressed.push(a.name.clone());
        std::thread::sleep(Duration::from_millis(if forced { 3000 } else { 600 }));
        if forced {
            eprintln!("   forced {}: before {before:?}", a.name);
            eprintln!("   forced {}: after  {:?}", a.name, look());
            // BENCH_DUMP=<dir> saves the key image after the press, to look at it.
            if let (Ok(dir), Some((_, Some(img), _))) =
                (std::env::var("BENCH_DUMP"), host.runtime_visual(&ctx(i)))
            {
                use base64::Engine;
                if let Some((head, data)) = img.split_once(";base64,") {
                    let ext = if head.contains("svg") { "svg" } else { "png" };
                    if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(data) {
                        let name: String = a.name.chars().filter(|c| c.is_alphanumeric()).collect();
                        let _ =
                            std::fs::write(Path::new(&dir).join(format!("{name}.{ext}")), bytes);
                    }
                }
            }
            // BENCH_TOGGLE=1 presses again to put a toggle back.
            if std::env::var("BENCH_TOGGLE").is_ok() {
                r.problems.extend(press());
                std::thread::sleep(Duration::from_millis(3000));
                eprintln!("   forced {}: again  {:?}", a.name, look());
            }
        }
        if !host.is_connected(&uuid) {
            r.problems
                .push(format!("disconnected after pressing {}", a.name));
            break;
        }
    }
    std::thread::sleep(Duration::from_secs(2));
    if !host.is_connected(&uuid) || (!html && failed(host, &uuid).is_some()) {
        r.problems
            .push(format!("not running at the end ({:?})", host.status(&uuid)));
    }

    // Property Inspectors (settings pages), up to 4 per plugin.
    for (i, a) in actions
        .iter()
        .enumerate()
        .filter(|(_, a)| a.has_property_inspector)
        .take(4)
    {
        r.inspectors_tried += 1;
        let Ok(Some(url)) = host.property_inspector_url(&uuid, &a.uuid, &ctx(i)) else {
            continue;
        };
        let edge = Edge::open(&local(&url, srv), &base.join(format!("edge-pi-{i}")));
        if wait(Duration::from_secs(30), || host.pi_connected(&ctx(i))) {
            r.inspectors_ok += 1;
        } else {
            let detail = edge
                .as_ref()
                .map(|e| e.problems().join(" | "))
                .unwrap_or_default();
            r.problems
                .push(format!("inspector of {} did not connect {detail}", a.name));
        }
        drop(edge);
    }

    // BENCH_HOLD=<seconds> keeps the plugin running for manual probing (e.g. its web UI).
    if let Some(secs) = std::env::var("BENCH_HOLD")
        .ok()
        .and_then(|v| v.parse().ok())
    {
        eprintln!("   holding {uuid} for {secs} s");
        std::thread::sleep(Duration::from_secs(secs));
    }
    r.opened_urls = urls.lock().unwrap().clone();
    r.log_errors = log_errors(&base.join("logs"), &uuid);
    host.set_visible(Vec::new(), (8, rows));
    drop(edges);
    host.stop_plugin(&uuid);
    let _ = host.uninstall(&uuid);
    r.verdict = match (r.problems.is_empty(), r.log_errors.is_empty()) {
        (true, true) => "PASS",
        (true, false) => "PASS*",
        _ => "FAIL",
    }
    .into();
    r
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut only: Option<Vec<String>> = None;
    let mut source = "catalog".to_string();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--only" {
            only = it.next().map(|s| s.split(',').map(String::from).collect());
        } else {
            source = a.clone();
        }
    }
    let entries: Vec<StoreEntry> = if source == "catalog" {
        store::catalog()
    } else {
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&source).unwrap()).unwrap();
        serde_json::from_value(v.get("plugins").cloned().unwrap_or(v)).unwrap()
    };
    let entries: Vec<StoreEntry> = entries
        .into_iter()
        .filter(|e| only.as_ref().map_or(true, |o| o.contains(&e.id)))
        .collect();

    let base = std::env::temp_dir().join("deckless-plugin-bench");
    let _ = std::fs::remove_dir_all(base.join("plugins"));
    let _ = std::fs::remove_dir_all(base.join("logs"));
    // Edge profiles and console logs of earlier runs.
    if let Ok(entries) = std::fs::read_dir(&base) {
        for e in entries.flatten() {
            if e.file_name().to_string_lossy().starts_with("edge-") {
                let p = e.path();
                let _ = if p.is_dir() {
                    std::fs::remove_dir_all(&p)
                } else {
                    std::fs::remove_file(&p)
                };
            }
        }
    }
    for d in ["plugins", "plugin-settings", "logs"] {
        std::fs::create_dir_all(base.join(d)).unwrap();
    }
    // `protocol::handle` serves from the data dir's plugins folder.
    std::env::set_var("DECKLESS_DATA_DIR", &base);
    std::env::remove_var("DECKLESS_NODE_EXE");
    let urls = Arc::new(Mutex::new(Vec::new()));
    let u = urls.clone();
    deckless_lib::sdk_host::set_open_url_hook(move |url| u.lock().unwrap().push(url.to_string()));

    let host = Host::start(
        &base.join("plugins"),
        &base.join("plugin-settings"),
        &base.join("logs"),
        None,
    )
    .unwrap();
    let (srv, mut server) = start_server(&base.join("plugins"));
    eprintln!("plugin files served on http://127.0.0.1:{srv}/");
    let mut reports = Vec::new();
    let mut verdicts: HashMap<String, usize> = HashMap::new();
    for e in &entries {
        eprintln!("== {} ({}, {})", e.name, e.id, e.runtime);
        let r = test_plugin(&host, &base, srv, e, &urls);
        eprintln!(
            "   {} reg={:?}s actions={} drawn={} pressed={} skipped={} pi={}/{} urls={:?}",
            r.verdict,
            r.register_s.map(|s| (s * 10.0).round() / 10.0),
            r.actions,
            r.drawn,
            r.pressed.len(),
            r.skipped.len(),
            r.inspectors_ok,
            r.inspectors_tried,
            r.opened_urls
        );
        for p in &r.problems {
            eprintln!("   ! {p}");
        }
        for l in r.log_errors.iter().take(3) {
            eprintln!("   log: {l}");
        }
        *verdicts.entry(r.verdict.clone()).or_default() += 1;
        reports.push(r);
    }
    let _ = server.kill();
    std::fs::write(
        "plugin-bench-report.json",
        serde_json::to_string_pretty(&reports).unwrap(),
    )
    .unwrap();
    eprintln!("\nverdicts: {verdicts:?} (report: plugin-bench-report.json)");
}
