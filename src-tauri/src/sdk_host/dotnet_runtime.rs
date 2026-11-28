//! Private .NET runtimes for C# plugins, so nobody has to install .NET themselves.
//!
//! Many plugins are framework-dependent .NET apps: `<name>.exe` plus
//! `<name>.runtimeconfig.json`, which names the shared frameworks they need
//! (`Microsoft.NETCore.App`, often `Microsoft.WindowsDesktop.App`) and their major version.
//! Without that runtime the exe exits at once with 0x80008096. When Windows does not have
//! the major the plugin needs, the official runtime zips are downloaded from Microsoft,
//! checked against SHA-512 values pinned here (from the release metadata) and merged into
//! `%APPDATA%\Deckless\runtimes\dotnet`; the plugin then starts with `DOTNET_ROOT` set to it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context};
use parking_lot::Mutex;
use serde_json::Value;
use sha2::Sha512;

pub struct DotnetRelease {
    pub major: u32,
    pub version: &'static str,
    runtime_sha512: &'static str,
    runtime_size: u64,
    desktop_sha512: &'static str,
    desktop_size: u64,
}

/// Latest patch of each major (release metadata checked 2026-11-28).
const RELEASES: &[DotnetRelease] = &[
    DotnetRelease {
        major: 6,
        version: "6.0.36",
        runtime_sha512: "935db5c6cee19f2c016e67168bfae7b491044735de76c673abb3b125dd325fd5e779d7efe12ba80178d46689ae70a25e558a3fa846417d44c5f4ca256e7f4bf2",
        runtime_size: 33057872,
        desktop_sha512: "cee88fef07643dceb3d34ea71b64eeae85b8e39e7042bc4d35bc3a1f1df29373681dc48e31c01c9f593ec412699f6762b6fc5817433283c89df35a27ce8885bf",
        desktop_size: 36315065,
    },
    DotnetRelease {
        major: 8,
        version: "8.0.34",
        runtime_sha512: "d86d165a29dcdb71df23dd150a3fc5db6386fa55da5cb18c0c22889a0dab5071a3a2d852572e6cebfecf12b489870ac76243ae35665a746ed5b1011e7c68979d",
        runtime_size: 33343771,
        desktop_sha512: "e2d06ff86f9bac6a72e0c624364f400f53d0361220d926db59baeffddc8e9483c4f80cf8eaebd5dc836e07a1d72293c7a75ec2adbf90c33957efe7771f5c2558",
        desktop_size: 36813213,
    },
    DotnetRelease {
        major: 9,
        version: "9.0.23",
        runtime_sha512: "9d8a933589fa79a381d1b831f07ef79793de3f406262bc076b969ea01a85744d6bb45dd64458ee8949e0d69574fb0f0b8949eb3b939afcecf9d071f9615c6acf",
        runtime_size: 35994557,
        desktop_sha512: "565f8d5f0b7e38270dcc58dbe3bc1790dbde3d3aa8b07c2d923352c1073556e6d1e6340d198a535444461b9bf4f06e51906688416f8fc96247959c3c2c277763",
        desktop_size: 39127835,
    },
    DotnetRelease {
        major: 10,
        version: "10.0.15",
        runtime_sha512: "06f0bedd59ae4ac722ada805a6d6bbf605bcdc790c71f59b7003878072902b5cde5dec8c40c0baa81192660d4748e9d79afdbdcb0c0ea9d6b821d0a044c4c6dd",
        runtime_size: 36980907,
        desktop_sha512: "d82ee2e70f0c1ee7af3a908a944541993782aa80a3fd2b2e02a3fdf27edc81c0ad946f14a3fe34bae295f1b7a23f5d35a466239726e4457bb200de0344e077c4",
        desktop_size: 39170881,
    },
];

const NETCORE: &str = "Microsoft.NETCore.App";
const DESKTOP: &str = "Microsoft.WindowsDesktop.App";
const MAX_DOWNLOAD: u64 = 150 * 1024 * 1024;

/// What a framework-dependent .NET plugin needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Needs {
    pub major: u32,
    /// Needs Microsoft.WindowsDesktop.App (WinForms / WPF) besides the base runtime.
    pub desktop: bool,
}

/// How to start a plugin exe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Plan {
    /// Not a framework-dependent .NET app, or Windows already has the runtime.
    AsIs,
    /// Start with `DOTNET_ROOT` = this folder (and roll forward to a newer major when the
    /// plugin's major is not one we pin).
    Private { root: PathBuf, roll_forward: bool },
    /// The runtime has to be downloaded first.
    Download(Needs),
}

/// Reads `<exe>.runtimeconfig.json` next to the plugin exe.
pub fn needs(exe: &Path) -> Option<Needs> {
    let text = std::fs::read_to_string(exe.with_extension("runtimeconfig.json")).ok()?;
    let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    let opts = &v["runtimeOptions"];
    let mut list: Vec<&Value> = opts["frameworks"]
        .as_array()
        .map(|a| a.iter().collect())
        .unwrap_or_default();
    if opts["framework"].is_object() {
        list.push(&opts["framework"]);
    }
    let mut major = None::<u32>;
    let mut desktop = false;
    for f in list {
        let name = f["name"].as_str().unwrap_or_default();
        let m = f["version"]
            .as_str()
            .and_then(|v| v.split('.').next()?.parse::<u32>().ok());
        if name == NETCORE || name == DESKTOP {
            desktop |= name == DESKTOP;
            major = major.max(m);
        }
    }
    Some(Needs {
        major: major?,
        desktop,
    })
}

/// The pinned release for a major: the same one, else the next newer one (started with
/// roll-forward), else the newest.
fn release_for(major: u32) -> &'static DotnetRelease {
    RELEASES
        .iter()
        .find(|r| r.major >= major)
        .unwrap_or(&RELEASES[RELEASES.len() - 1])
}

/// Does `root` have hostfxr and the frameworks in a version of `major`?
fn has(root: &Path, major: u32, desktop: bool) -> bool {
    let has_major = |dir: PathBuf| {
        std::fs::read_dir(dir).ok().is_some_and(|it| {
            it.flatten().any(|e| {
                e.file_name()
                    .to_string_lossy()
                    .split('.')
                    .next()
                    .and_then(|m| m.parse::<u32>().ok())
                    == Some(major)
            })
        })
    };
    root.join("host").join("fxr").is_dir()
        && has_major(root.join("shared").join(NETCORE))
        && (!desktop || has_major(root.join("shared").join(DESKTOP)))
}

fn system_root() -> PathBuf {
    std::env::var_os("ProgramFiles")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"))
        .join("dotnet")
}

pub fn private_root(runtimes: &Path) -> PathBuf {
    runtimes.join("dotnet")
}

/// Decides how to start `exe`.
pub fn plan(runtimes: &Path, exe: &Path) -> Plan {
    let Some(n) = needs(exe) else {
        return Plan::AsIs;
    };
    if has(&system_root(), n.major, n.desktop) {
        return Plan::AsIs;
    }
    let r = release_for(n.major);
    let root = private_root(runtimes);
    if has(&root, r.major, n.desktop) {
        return Plan::Private {
            root,
            roll_forward: r.major != n.major,
        };
    }
    Plan::Download(n)
}

// ---- Download ------------------------------------------------------------------------

pub type Done = Box<dyn FnOnce(Result<(), String>) + Send>;
pub type Progress = std::sync::Arc<dyn Fn(u64, u64) + Send + Sync>;

type Waiters = HashMap<(u32, bool), Vec<Done>>;
static PENDING: Mutex<Option<Waiters>> = Mutex::new(None);

/// Makes sure the runtime for `needs` is in the private root, downloading it once on a
/// background thread; several plugins may wait for the same download.
pub fn ensure(runtimes: &Path, needs: Needs, progress: Progress, done: Done) {
    let r = release_for(needs.major);
    let key = (r.major, needs.desktop);
    {
        let mut pending = PENDING.lock();
        let map = pending.get_or_insert_with(HashMap::new);
        if let Some(w) = map.get_mut(&key) {
            w.push(done);
            return;
        }
        map.insert(key, vec![done]);
    }
    let runtimes = runtimes.to_path_buf();
    let spawned = std::thread::Builder::new()
        .name(format!("dotnet-download-{}", r.version))
        .spawn(move || {
            let result = install(&runtimes, r, needs.desktop, &*progress).map_err(|e| {
                tracing::error!(version = r.version, "cannot prepare .NET: {e:#}");
                format!("{e:#}")
            });
            finish(key, result);
        });
    if let Err(e) = spawned {
        finish(key, Err(format!("cannot start the download: {e}")));
    }
}

fn finish(key: (u32, bool), result: Result<(), String>) {
    let waiters = PENDING
        .lock()
        .as_mut()
        .and_then(|m| m.remove(&key))
        .unwrap_or_default();
    for w in waiters {
        w(result.clone());
    }
}

fn install(
    runtimes: &Path,
    r: &DotnetRelease,
    desktop: bool,
    progress: &dyn Fn(u64, u64),
) -> anyhow::Result<()> {
    let root = private_root(runtimes);
    std::fs::create_dir_all(&root)?;
    let mut parts = vec![(
        format!(
            "https://builds.dotnet.microsoft.com/dotnet/Runtime/{v}/dotnet-runtime-{v}-win-x64.zip",
            v = r.version
        ),
        r.runtime_sha512,
        r.runtime_size,
    )];
    if desktop {
        parts.push((
            format!(
                "https://builds.dotnet.microsoft.com/dotnet/WindowsDesktop/{v}/windowsdesktop-runtime-{v}-win-x64.zip",
                v = r.version
            ),
            r.desktop_sha512,
            r.desktop_size,
        ));
    }
    let total: u64 = parts.iter().map(|p| p.2).sum();
    let agent = crate::net::agent(std::time::Duration::from_secs(30 * 60));
    let tmp = runtimes.join(format!(".dotnet-{}.tmp", r.version));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp)?;
    let result = (|| {
        let mut before = 0u64;
        for (i, (url, sha, size)) in parts.iter().enumerate() {
            let zip = runtimes.join(format!(".dotnet-{}-{i}.zip.part", r.version));
            tracing::info!(%url, "downloading .NET for plugins");
            let got = crate::net::download(&agent, url, &zip, MAX_DOWNLOAD, *size, &|d, _| {
                progress(before + d, total)
            })
            .context("cannot download .NET");
            let checked = got.and_then(|_| {
                if crate::net::file_digest::<Sha512>(&zip)? != *sha {
                    bail!("the downloaded .NET does not match its checksum");
                }
                extract(&zip, &tmp)
            });
            let _ = std::fs::remove_file(&zip);
            checked?;
            before += size;
        }
        merge(&tmp, &root)?;
        if !has(&root, r.major, desktop) {
            bail!(".NET {} is incomplete after extracting", r.version);
        }
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    result
}

fn extract(zip_path: &Path, dest: &Path) -> anyhow::Result<()> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(zip_path)?)
        .context("the downloaded .NET is not a valid archive")?;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        let Some(rel) = super::install::safe_relative_path(entry.name()) else {
            bail!("the .NET archive contains an unsafe path");
        };
        let out = dest.join(rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&out)?;
            continue;
        }
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::io::copy(&mut entry, &mut std::fs::File::create(&out)?)?;
    }
    Ok(())
}

/// Moves `src` into `dst` without touching what is there: version folders
/// (`shared/<framework>/<version>`, `host/fxr/<version>`) appear in one rename each, so a
/// runtime is either complete or absent, and another major already installed stays as is.
fn merge(src: &Path, dst: &Path) -> anyhow::Result<()> {
    std::fs::create_dir_all(dst)?;
    for e in std::fs::read_dir(src)?.flatten() {
        let from = e.path();
        let to = dst.join(e.file_name());
        if !to.exists() {
            std::fs::rename(&from, &to)
                .or_else(|_| copy_tree(&from, &to))
                .with_context(|| format!("cannot place {}", to.display()))?;
        } else if from.is_dir() && to.is_dir() {
            merge(&from, &to)?;
        }
    }
    Ok(())
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from)?.flatten() {
            copy_tree(&e.path(), &to.join(e.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(from, to).map(|_| ())
    }
}

/// Removes half-finished downloads.
pub fn cleanup(runtimes: &Path) {
    let Ok(entries) = std::fs::read_dir(runtimes) else {
        return;
    };
    for e in entries.flatten() {
        if e.file_name().to_string_lossy().starts_with(".dotnet-") {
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

    fn exe_with_config(dir: &Path, json: &str) -> PathBuf {
        let exe = dir.join("com.example.plugin.exe");
        std::fs::write(&exe, b"MZ").unwrap();
        std::fs::write(dir.join("com.example.plugin.runtimeconfig.json"), json).unwrap();
        exe
    }

    #[test]
    fn reads_runtimeconfig() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = exe_with_config(
            tmp.path(),
            r#"{"runtimeOptions":{"tfm":"net8.0","frameworks":[
                {"name":"Microsoft.NETCore.App","version":"8.0.0"},
                {"name":"Microsoft.WindowsDesktop.App","version":"8.0.0"}]}}"#,
        );
        assert_eq!(
            needs(&exe),
            Some(Needs {
                major: 8,
                desktop: true
            })
        );
        let exe = exe_with_config(
            tmp.path(),
            "\u{feff}{\"runtimeOptions\":{\"framework\":{\"name\":\"Microsoft.NETCore.App\",\"version\":\"6.0.0\"}}}",
        );
        assert_eq!(
            needs(&exe),
            Some(Needs {
                major: 6,
                desktop: false
            })
        );
        // Native or .NET Framework exe: no runtimeconfig.
        assert_eq!(needs(&tmp.path().join("other.exe")), None);
    }

    #[test]
    fn detects_installed_frameworks_and_plans() {
        let tmp = tempfile::tempdir().unwrap();
        let runtimes = tmp.path().join("runtimes");
        let root = private_root(&runtimes);
        std::fs::create_dir_all(root.join("host/fxr/8.0.34")).unwrap();
        std::fs::create_dir_all(root.join("shared").join(NETCORE).join("8.0.34")).unwrap();
        assert!(has(&root, 8, false));
        assert!(!has(&root, 8, true));
        assert!(!has(&root, 9, false));

        let plugin = tmp.path().join("plugin");
        std::fs::create_dir_all(&plugin).unwrap();
        let exe = exe_with_config(
            &plugin,
            r#"{"runtimeOptions":{"framework":{"name":"Microsoft.NETCore.App","version":"7.0.0"}}}"#,
        );
        // 7 is not pinned: 8 is used with roll-forward, unless Windows has a 7.
        if !has(&system_root(), 7, false) {
            assert_eq!(
                plan(&runtimes, &exe),
                Plan::Private {
                    root: root.clone(),
                    roll_forward: true
                }
            );
        }
        assert_eq!(plan(&runtimes, &plugin.join("native.exe")), Plan::AsIs);
    }

    #[test]
    fn merge_keeps_existing_versions() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        let dst = tmp.path().join("dst");
        std::fs::create_dir_all(src.join("shared/X/9.0.1")).unwrap();
        std::fs::write(src.join("shared/X/9.0.1/a.dll"), b"new").unwrap();
        std::fs::write(src.join("dotnet.exe"), b"new").unwrap();
        std::fs::create_dir_all(dst.join("shared/X/8.0.1")).unwrap();
        std::fs::write(dst.join("dotnet.exe"), b"old").unwrap();
        merge(&src, &dst).unwrap();
        assert!(dst.join("shared/X/8.0.1").is_dir());
        assert_eq!(
            std::fs::read(dst.join("shared/X/9.0.1/a.dll")).unwrap(),
            b"new"
        );
        assert_eq!(std::fs::read(dst.join("dotnet.exe")).unwrap(), b"old");
    }

    #[test]
    fn pinned_hashes_look_valid() {
        for r in RELEASES {
            assert_eq!(r.runtime_sha512.len(), 128, "{}", r.version);
            assert_eq!(r.desktop_sha512.len(), 128, "{}", r.version);
            assert!(r.version.starts_with(&format!("{}.", r.major)));
        }
    }
}
