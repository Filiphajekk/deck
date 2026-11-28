//! In-app updates from GitHub Releases.
//!
//! Every release (made with `scripts/release.mjs`) uploads the NSIS installer, its
//! minisign signature and `latest.json`. The app reads
//! `releases/latest/download/latest.json`, and installs only installers signed with the
//! key whose public half is in `tauri.conf.json`, so a tampered download is refused.
//! Installing runs the installer in passive mode, which closes the app and starts the
//! new version.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use anyhow::{anyhow, bail};
use parking_lot::Mutex;
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::{Update, Updater, UpdaterExt};

/// How often a running app looks for a new version (first check shortly after start).
const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);
const FIRST_CHECK_AFTER: Duration = Duration::from_secs(20);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub current_version: String,
    /// What changed (the release notes from CHANGELOG.md).
    pub notes: String,
    pub date: Option<String>,
}

/// The newest update found by the last check.
static FOUND: Mutex<Option<Update>> = Mutex::new(None);
static INSTALLING: AtomicBool = AtomicBool::new(false);
/// Set once hooks and plugins were closed for the installer.
static CLOSED_FOR_INSTALL: AtomicBool = AtomicBool::new(false);

pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

fn info_of(u: &Update) -> UpdateInfo {
    UpdateInfo {
        version: u.version.clone(),
        current_version: u.current_version.clone(),
        notes: u.body.clone().unwrap_or_default(),
        date: u.date.map(|d| d.to_string()),
    }
}

fn updater(app: &AppHandle) -> anyhow::Result<Updater> {
    Ok(app
        .updater_builder()
        .timeout(Duration::from_secs(60))
        // The installer replaces deckless.exe: hooks, plugins and logs are closed first.
        .on_before_exit(|| {
            tracing::info!("closing for the update installer");
            CLOSED_FOR_INSTALL.store(true, Ordering::SeqCst);
            crate::app::prepare_exit();
        })
        .build()?)
}

/// Asks GitHub for a newer version. `None` = this is the newest one.
pub async fn check(app: &AppHandle) -> anyhow::Result<Option<UpdateInfo>> {
    let update = updater(app)?.check().await.map_err(|e| {
        tracing::warn!("update check failed: {e}");
        anyhow!("{e}")
    })?;
    let info = update.as_ref().map(info_of);
    *FOUND.lock() = update;
    match &info {
        Some(i) => {
            tracing::info!(version = %i.version, "update available");
            let _ = app.emit("update:available", i);
        }
        None => tracing::debug!("no update available"),
    }
    Ok(info)
}

/// The update found by the last check, if any.
pub fn available() -> Option<UpdateInfo> {
    FOUND.lock().as_ref().map(info_of)
}

/// Downloads the update (progress in `update:progress`, percent), verifies its signature
/// and starts the installer. On success the process ends here.
pub async fn install(app: &AppHandle) -> anyhow::Result<()> {
    if INSTALLING.swap(true, Ordering::SeqCst) {
        bail!("the update is already being installed");
    }
    let result = install_inner(app).await;
    INSTALLING.store(false, Ordering::SeqCst);
    result
}

async fn install_inner(app: &AppHandle) -> anyhow::Result<()> {
    let found = FOUND.lock().clone();
    let update = match found {
        Some(u) => u,
        None => updater(app)?
            .check()
            .await?
            .ok_or_else(|| anyhow!("no update is available"))?,
    };
    tracing::info!(version = %update.version, "downloading update");
    let mut downloaded = 0u64;
    let last = AtomicU64::new(u64::MAX);
    let bytes = update
        .download(
            |chunk, total| {
                downloaded += chunk as u64;
                let percent = total
                    .and_then(|t| (downloaded * 100).checked_div(t))
                    .unwrap_or(0)
                    .min(100);
                if last.swap(percent, Ordering::Relaxed) != percent {
                    let _ = app.emit("update:progress", percent);
                }
            },
            || {},
        )
        .await
        .map_err(|e| anyhow!("{e}"))?;
    // A wrong signature is reported to the user and nothing is touched.
    update
        .verify(&bytes)
        .map_err(|e| anyhow!("the update is not signed correctly: {e}"))?;
    let _ = app.emit("update:installing", ());
    // Runs the installer and exits the process.
    if let Err(e) = update.install(bytes) {
        if CLOSED_FOR_INSTALL.load(Ordering::SeqCst) {
            // Hooks and plugins are already closed: start over cleanly.
            crate::diag::append_crash(&format!("update installer could not start: {e}"));
            app.restart();
        }
        bail!("the update could not be installed: {e}");
    }
    Ok(())
}

/// Background check after start and then every few hours (release builds only, and only
/// while "check for updates" is on). Finding one shows a banner in the editor.
pub fn start_background_checks(app: AppHandle) {
    if cfg!(debug_assertions) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_CHECK_AFTER).await;
        loop {
            let enabled = crate::app::try_core().is_some_and(|c| c.config.read().check_updates);
            if enabled && !INSTALLING.load(Ordering::SeqCst) {
                let _ = check(&app).await;
            }
            tokio::time::sleep(CHECK_EVERY).await;
        }
    });
}
