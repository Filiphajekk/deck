//! A Node plugin on a PC without a suitable Node.js: the host downloads the pinned runtime
//! from nodejs.org (~40 MB), verifies it and starts the plugin on it. Ignored by default;
//! run with `cargo test --test node_runtime_online -- --ignored`.
//! (Separate test binary: the other host tests force the PATH Node via an env variable.)

use std::path::Path;
use std::time::{Duration, Instant};

use deckless_lib::sdk_host::{Host, PluginStatus};

#[test]
#[ignore = "needs internet access"]
fn downloads_node_and_starts_plugin() {
    std::env::remove_var("DECKLESS_NODE_EXE");
    let tmp = tempfile::tempdir().unwrap();
    let logs = tmp.path().join("logs");
    std::fs::create_dir_all(&logs).unwrap();
    let host = Host::start(
        &tmp.path().join("plugins"),
        &tmp.path().join("s"),
        &logs,
        None,
    )
    .unwrap();
    // The test plugin asks for Node 24 (it uses the WebSocket client built into Node 22+).
    // The download itself, so a failure shows its reason (the host would fall back to
    // the Node.js on PATH).
    let (tx, rx) = std::sync::mpsc::channel();
    deckless_lib::sdk_host::node_runtime::ensure(
        &tmp.path().join("runtimes"),
        24,
        std::sync::Arc::new(|_, _, _| {}),
        Box::new(move |r| tx.send(r).unwrap()),
    );
    let exe = rx.recv_timeout(Duration::from_secs(600)).unwrap().unwrap();
    let out = std::process::Command::new(&exe)
        .arg("--version")
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("v24."));

    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../tests/fixtures/com.deckless.testplugin.sdPlugin");
    let info = host.install(&fixture).unwrap();
    let start = Instant::now();
    while !host.is_connected(&info.uuid) {
        if let Some(PluginStatus::RuntimeFailed(e) | PluginStatus::Error(e)) =
            host.status(&info.uuid)
        {
            panic!("plugin failed: {e}");
        }
        assert!(start.elapsed() < Duration::from_secs(600), "timed out");
        std::thread::sleep(Duration::from_millis(100));
    }
    let exe = tmp.path().join("runtimes/node-v24.22.3/node.exe");
    assert!(exe.is_file(), "runtime not in {}", exe.display());
    assert!(exe.with_file_name("LICENSE").is_file());
    host.stop_all();
}
