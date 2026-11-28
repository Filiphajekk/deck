//! Private Node.js runtimes for plugins, so nobody has to install Node.js themselves.
//!
//! Like the Stream Deck app, which ships its own Node, every Node plugin runs on the major
//! version its manifest asks for (`"Nodejs": { "Version": "20" }`). Plugins may bundle
//! native modules that only load in that major, so "any Node on PATH" is not good enough.
//! The runtime is downloaded from nodejs.org the first time a plugin needs it, checked
//! against a SHA-256 pinned here, and kept in `%APPDATA%\Deckless\runtimes\node-<version>`.
//! Only `node.exe` and its licence are extracted (plugins bring their own `node_modules`).

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::{bail, Context};
use parking_lot::Mutex;
use sha2::{Digest, Sha256};

/// One pinned Node.js release (hashes from the release's SHASUMS256.txt).
#[derive(Debug, PartialEq, Eq)]
pub struct NodeRelease {
    pub major: u32,
    pub version: &'static str,
    sha256: &'static str,
    /// Size of the zip, used for progress before the server tells us.
    pub size: u64,
}

/// Plugins in the store ask for 20, 24 and 26 (checked 2026-11-28).
const RELEASES: &[NodeRelease] = &[
    NodeRelease {
        major: 20,
        version: "v20.20.2",
        sha256: "dc3700fdd57a63eedb8fd7e3c7baaa32e6a740a1b904167ff4204bc68ed8bf77",
        size: 30_283_903,
    },
    NodeRelease {
        major: 22,
        version: "v22.23.5",
        sha256: "4a191082e9706866830379d577d2cc8a50c776fcd9436a8d061b063ed0d9a0e3",
        size: 35_630_346,
    },
    NodeRelease {
        major: 24,
        version: "v24.22.3",
        sha256: "e612af99f626ab415ea225af6bce5c971feb448cb5cae250bb1c3fa50c5f7d9f",
        size: 37_762_649,
    },
    NodeRelease {
        major: 26,
        version: "v26.13.1",
        sha256: "e2edda75bfb089654705cf65a13b58933bfd5f57148e8ebda916f58a2474f1f7",
        size: 41_166_246,
    },
];

/// Manifests without a Node version run on Node 20 in the Stream Deck app.
pub const DEFAULT_MAJOR: u32 = 20;
const MAX_DOWNLOAD: u64 = 120 * 1024 * 1024;
const USER_AGENT: &str = concat!("Deckless/", env!("CARGO_PKG_VERSION"));

/// The release used for a requested major: the same major, else the closest newer one
/// (Node keeps backwards compatibility within reason), else the newest we have.
pub fn release_for(major: u32) -> &'static NodeRelease {
    RELEASES
        .iter()
        .find(|r| r.major >= major)
        .unwrap_or(&RELEASES[RELEASES.len() - 1])
}

/// Major version from a manifest value such as "20", "20.x", "v24.1.0" or "".
pub fn parse_major(v: &str) -> u32 {
    let digits: String = v
        .trim()
        .trim_start_matches(['v', 'V'])
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().unwrap_or(DEFAULT_MAJOR)
}

fn install_dir(root: &Path, r: &NodeRelease) -> PathBuf {
    root.join(format!("node-{}", r.version))
}

/// `node.exe` of an already downloaded runtime.
pub fn installed(root: &Path, r: &NodeRelease) -> Option<PathBuf> {
    let exe = install_dir(root, r).join("node.exe");
    exe.is_file().then_some(exe)
}

/// Node on PATH with its major version (asked once per app run; PATH does not change
/// for a running process anyway).
pub fn system_node() -> Option<&'static (PathBuf, u32)> {
    static SYSTEM: OnceLock<Option<(PathBuf, u32)>> = OnceLock::new();
    SYSTEM
        .get_or_init(|| {
            let exe = super::find_node()?;
            let major = node_major(&exe)?;
            Some((exe, major))
        })
        .as_ref()
}

fn node_major(exe: &Path) -> Option<u32> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new(exe)
        .arg("--version")
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(windows::Win32::System::Threading::CREATE_NO_WINDOW.0)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    text.trim()
        .strip_prefix('v')?
        .split('.')
        .next()?
        .parse()
        .ok()
}

/// A Node that can run a plugin wanting `major` right now, without downloading.
/// `DECKLESS_NODE_EXE` forces one (used by the integration tests).
pub fn locate(root: &Path, major: u32) -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("DECKLESS_NODE_EXE") {
        return Some(PathBuf::from(p));
    }
    let r = release_for(major);
    if let Some(exe) = installed(root, r) {
        return Some(exe);
    }
    system_node()
        .filter(|(_, m)| *m == r.major)
        .map(|(p, _)| p.clone())
}

// ---- Download ------------------------------------------------------------------------

pub type Done = Box<dyn FnOnce(Result<PathBuf, String>) + Send>;
pub type Progress = std::sync::Arc<dyn Fn(&'static NodeRelease, u64, u64) + Send + Sync>;

/// Callbacks waiting for a download in progress, by Node version.
static PENDING: Mutex<Option<HashMap<&'static str, Vec<Done>>>> = Mutex::new(None);

/// Makes sure the runtime for `major` exists and calls `done` with its `node.exe`.
/// Several plugins can wait for the same runtime; it is downloaded only once, on a
/// background thread, so neither the UI nor the plugin host ever waits for the network.
pub fn ensure(root: &Path, major: u32, progress: Progress, done: Done) {
    let r = release_for(major);
    if let Some(exe) = installed(root, r) {
        done(Ok(exe));
        return;
    }
    {
        let mut pending = PENDING.lock();
        let map = pending.get_or_insert_with(HashMap::new);
        if let Some(waiters) = map.get_mut(r.version) {
            waiters.push(done);
            return;
        }
        map.insert(r.version, vec![done]);
    }
    let root = root.to_path_buf();
    let spawned = std::thread::Builder::new()
        .name(format!("node-download-{}", r.version))
        .spawn(move || {
            let result = download_and_install(&root, r, &|done, total| progress(r, done, total))
                .map_err(|e| {
                    tracing::error!(version = r.version, "cannot prepare Node.js: {e:#}");
                    format!("{e:#}")
                });
            finish(r, result);
        });
    if let Err(e) = spawned {
        finish(r, Err(format!("cannot start the download: {e}")));
    }
}

fn finish(r: &NodeRelease, result: Result<PathBuf, String>) {
    let waiters = PENDING
        .lock()
        .as_mut()
        .and_then(|m| m.remove(r.version))
        .unwrap_or_default();
    for w in waiters {
        w(result.clone());
    }
}

fn agent() -> ureq::Agent {
    // ~40 MB; generous for slow connections, but a stalled download still ends.
    crate::net::agent(std::time::Duration::from_secs(30 * 60))
}

fn download_and_install(
    root: &Path,
    r: &'static NodeRelease,
    progress: &dyn Fn(u64, u64),
) -> anyhow::Result<PathBuf> {
    std::fs::create_dir_all(root)?;
    let url = format!(
        "https://nodejs.org/dist/{v}/node-{v}-win-x64.zip",
        v = r.version
    );
    tracing::info!(%url, "downloading Node.js for plugins");
    let part = root.join(format!(".node-{}.zip.part", r.version));
    let result = (|| {
        let mut resp = agent()
            .get(&url)
            .header("User-Agent", USER_AGENT)
            .call()
            .context("cannot download Node.js")?;
        let total = resp.body().content_length().unwrap_or(r.size);
        let mut reader = resp.body_mut().with_config().limit(MAX_DOWNLOAD).reader();
        let mut file = std::fs::File::create(&part)?;
        let mut buf = vec![0u8; 256 * 1024];
        let mut got = 0u64;
        loop {
            let n = reader
                .read(&mut buf)
                .context("the download was interrupted")?;
            if n == 0 {
                break;
            }
            file.write_all(&buf[..n])?;
            got += n as u64;
            progress(got, total);
        }
        file.sync_all()?;
        drop(file);
        install_zip(&part, root, r)
    })();
    let _ = std::fs::remove_file(&part);
    result
}

/// Verifies the downloaded zip and extracts `node.exe` (+ licence) into its final folder.
/// The folder appears only when complete, so a cut-off download is never used.
pub fn install_zip(zip_path: &Path, root: &Path, r: &NodeRelease) -> anyhow::Result<PathBuf> {
    let mut hasher = Sha256::new();
    let mut f = std::fs::File::open(zip_path)?;
    std::io::copy(&mut f, &mut hasher)?;
    let hash: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if hash != r.sha256 {
        bail!("the downloaded Node.js does not match its checksum");
    }
    let tmp = root.join(format!(".node-{}.tmp", r.version));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp)?;
    let result = (|| {
        let mut zip = zip::ZipArchive::new(std::fs::File::open(zip_path)?)
            .context("the downloaded Node.js is not a valid archive")?;
        let prefix = format!("node-{}-win-x64/", r.version);
        let mut found = false;
        for name in ["node.exe", "LICENSE"] {
            let Ok(mut entry) = zip.by_name(&format!("{prefix}{name}")) else {
                continue;
            };
            let mut out = std::fs::File::create(tmp.join(name))?;
            std::io::copy(&mut entry, &mut out)?;
            out.sync_all()?;
            found |= name == "node.exe";
        }
        if !found {
            bail!("node.exe is missing in the Node.js archive");
        }
        let dest = install_dir(root, r);
        let _ = std::fs::remove_dir_all(&dest);
        std::fs::rename(&tmp, &dest)?;
        Ok(dest.join("node.exe"))
    })();
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&tmp);
    }
    result
}

/// Removes half-finished downloads and runtimes this version no longer uses (older
/// pinned versions). Runtimes still in use by a running plugin simply stay until the
/// next start.
pub fn cleanup(root: &Path) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    let keep: Vec<String> = RELEASES
        .iter()
        .map(|r| format!("node-{}", r.version))
        .collect();
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let stale =
            name.starts_with(".node-") || (name.starts_with("node-v") && !keep.contains(&name));
        if stale {
            let p = e.path();
            let _ = if p.is_dir() {
                std::fs::remove_dir_all(&p)
            } else {
                std::fs::remove_file(&p)
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_release_for_requested_major() {
        assert_eq!(release_for(20).major, 20);
        assert_eq!(release_for(24).major, 24);
        assert_eq!(release_for(26).major, 26);
        assert_eq!(release_for(16).major, 20);
        assert_eq!(release_for(21).major, 22);
        assert_eq!(release_for(99).major, 26);
    }

    #[test]
    fn parses_manifest_versions() {
        assert_eq!(parse_major("20"), 20);
        assert_eq!(parse_major(" v24.1.0 "), 24);
        assert_eq!(parse_major("26.x"), 26);
        assert_eq!(parse_major(""), DEFAULT_MAJOR);
        assert_eq!(parse_major("latest"), DEFAULT_MAJOR);
    }

    #[test]
    fn pinned_hashes_look_valid() {
        for r in RELEASES {
            assert_eq!(r.sha256.len(), 64, "{}", r.version);
            assert!(r.sha256.chars().all(|c| c.is_ascii_hexdigit()));
            assert!(r.version.starts_with(&format!("v{}.", r.major)));
        }
    }

    fn fake_release(zip: &Path) -> NodeRelease {
        let bytes = std::fs::read(zip).unwrap();
        let hash: String = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        NodeRelease {
            major: 20,
            version: "v20.0.0",
            sha256: Box::leak(hash.into_boxed_str()),
            size: bytes.len() as u64,
        }
    }

    fn write_zip(path: &Path, entries: &[(&str, &[u8])]) {
        let mut w = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        for (name, data) in entries {
            w.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            w.write_all(data).unwrap();
        }
        w.finish().unwrap();
    }

    #[test]
    fn installs_verified_zip_and_rejects_tampered_one() {
        let tmp = tempfile::tempdir().unwrap();
        let zip = tmp.path().join("node.zip");
        write_zip(
            &zip,
            &[
                ("node-v20.0.0-win-x64/node.exe", b"MZ fake"),
                ("node-v20.0.0-win-x64/LICENSE", b"MIT"),
                ("node-v20.0.0-win-x64/npm.cmd", b"not needed"),
            ],
        );
        let root = tmp.path().join("runtimes");
        std::fs::create_dir_all(&root).unwrap();
        let r = fake_release(&zip);
        let exe = install_zip(&zip, &root, &r).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"MZ fake");
        assert!(exe.with_file_name("LICENSE").is_file());
        assert!(!exe.with_file_name("npm.cmd").exists());
        assert_eq!(installed(&root, &r), Some(exe));

        let bad = NodeRelease {
            sha256: "0000000000000000000000000000000000000000000000000000000000000000",
            version: "v20.0.1",
            ..r
        };
        let err = install_zip(&zip, &root, &bad).unwrap_err();
        assert!(format!("{err:#}").contains("checksum"));
        assert!(installed(&root, &bad).is_none());
    }

    #[test]
    fn cleanup_removes_partial_and_unknown_versions() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let current = install_dir(root, &RELEASES[0]);
        std::fs::create_dir_all(&current).unwrap();
        std::fs::create_dir_all(root.join("node-v20.1.0")).unwrap();
        std::fs::create_dir_all(root.join(".node-v20.20.2.tmp")).unwrap();
        std::fs::write(root.join(".node-v20.20.2.zip.part"), b"x").unwrap();
        cleanup(root);
        assert!(current.is_dir());
        assert!(!root.join("node-v20.1.0").exists());
        assert!(!root.join(".node-v20.20.2.tmp").exists());
        assert!(!root.join(".node-v20.20.2.zip.part").exists());
    }
}
