use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gvmp_launcher_core::selfupdate;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::UpdaterExt;
use tokio::sync::{Mutex as AsyncMutex, MutexGuard};
use tokio::time::timeout;

use crate::Shared;

const EVENT: &str = "update-status";
const CHECK_TIMEOUT: Duration = Duration::from_secs(10);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(45);
const CLEANUP_ATTEMPTS: u32 = 40;
const CLEANUP_INTERVAL: Duration = Duration::from_millis(500);

static SWAPPING: Mutex<bool> = Mutex::new(false);
static READY: std::sync::Once = std::sync::Once::new();

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "phase", rename_all = "snake_case")]
enum UpdateStatus {
    Available { version: String },
    Downloading { received: u64, total: Option<u64> },
    Installing,
    CheckFailed,
    DownloadFailed,
    Failed,
}

enum Outcome {
    Unchanged,
    CheckFailed,
    DownloadFailed,
    Failed,
}

fn remove_previous_version() {
    let Ok(exe) = tauri::utils::platform::current_exe() else {
        return;
    };
    std::thread::spawn(move || {
        for _ in 0..CLEANUP_ATTEMPTS {
            {
                let swapping = SWAPPING.lock().unwrap();
                if *swapping || selfupdate::cleanup(&exe) {
                    return;
                }
            }
            std::thread::sleep(CLEANUP_INTERVAL);
        }
    });
}

#[tauri::command]
pub fn launcher_ready() {
    if !cfg!(debug_assertions) {
        READY.call_once(remove_previous_version);
    }
}

// Wait for a pending play command. Only a successful launch rules out a restart.
async fn lock_for_update(game_started: &AsyncMutex<bool>) -> Option<MutexGuard<'_, bool>> {
    let started = game_started.lock().await;
    if *started {
        return None;
    }
    Some(started)
}

async fn update(app: &AppHandle) -> Outcome {
    if cfg!(debug_assertions) {
        return Outcome::Unchanged;
    }
    let Ok(updater) = app.updater() else {
        return Outcome::CheckFailed;
    };
    let update = match timeout(CHECK_TIMEOUT, updater.check()).await {
        Ok(Ok(Some(update))) => update,
        Ok(Ok(None)) => return Outcome::Unchanged,
        _ => return Outcome::CheckFailed,
    };
    let state = app.state::<Shared>();
    let Some(_launch) = lock_for_update(&state.game_started).await else {
        return Outcome::Unchanged;
    };
    if !state.installs.lock().unwrap().is_empty() {
        return Outcome::Unchanged;
    }
    let Some(url) = state.config.launcher_download(&update.version) else {
        return Outcome::CheckFailed;
    };
    if update.download_url.as_str() != url {
        return Outcome::CheckFailed;
    }
    let _ = app.emit(
        EVENT,
        UpdateStatus::Available {
            version: update.version.clone(),
        },
    );
    let received = Arc::new(AtomicU64::new(0));
    let progress_app = app.clone();
    let install_app = app.clone();
    let download = update.download(
        move |chunk, total| {
            let received = received.fetch_add(chunk as u64, Ordering::SeqCst) + chunk as u64;
            let _ = progress_app.emit(EVENT, UpdateStatus::Downloading { received, total });
        },
        move || {
            let _ = install_app.emit(EVENT, UpdateStatus::Installing);
        },
    );
    let Ok(Ok(bytes)) = timeout(DOWNLOAD_TIMEOUT, download).await else {
        return Outcome::DownloadFailed;
    };
    let _ = state.update_download.set(url);
    let Ok(exe) = tauri::process::current_binary(&app.env()) else {
        return Outcome::Failed;
    };
    let replaced = tauri::async_runtime::spawn_blocking(move || {
        *SWAPPING.lock().unwrap() = true;
        if READY.is_completed() {
            selfupdate::replace(&exe, &bytes)
        } else {
            selfupdate::replace_before_ready(&exe, &bytes)
        }
    })
    .await;
    match replaced {
        Ok(Ok(())) => app.restart(),
        _ => Outcome::Failed,
    }
}

pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        match update(&app).await {
            Outcome::CheckFailed => {
                let _ = app.emit(EVENT, UpdateStatus::CheckFailed);
            }
            Outcome::DownloadFailed => {
                let _ = app.emit(EVENT, UpdateStatus::DownloadFailed);
            }
            Outcome::Failed => {
                let _ = app.emit(EVENT, UpdateStatus::Failed);
            }
            Outcome::Unchanged => {}
        }
        app.state::<Shared>()
            .update_settled
            .store(true, Ordering::SeqCst);
    });
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf};

    use tauri_plugin_updater::{RemoteRelease, UpdaterExt};

    use super::UpdateStatus;

    const TARGET: &str = "windows-x86_64";

    #[test]
    fn a_failed_start_allows_the_pending_update() {
        tauri::async_runtime::block_on(async {
            let started = super::AsyncMutex::new(false);
            let play = started.try_lock().unwrap();
            let mut update = std::pin::pin!(super::lock_for_update(&started));
            let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
            assert!(std::future::Future::poll(update.as_mut(), &mut cx).is_pending());
            drop(play);
            let _update = update.await.unwrap();
            assert!(started.try_lock().is_err());
        });
    }

    #[test]
    fn a_started_game_prevents_a_launcher_restart() {
        let started = super::AsyncMutex::new(true);
        assert!(tauri::async_runtime::block_on(super::lock_for_update(&started)).is_none());
    }

    #[test]
    fn reads_the_release_manifest_of_the_bare_program() {
        let version = env!("CARGO_PKG_VERSION");
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let base = config["plugins"]["updater"]["endpoints"][0]
            .as_str()
            .unwrap()
            .strip_suffix("/latest.json")
            .unwrap();
        let release: RemoteRelease = serde_json::from_value(serde_json::json!({
            "version": version,
            "pub_date": "2026-12-08T04:14:10.542Z",
            "platforms": {
                (TARGET): {
                    "signature": "c2lnbmF0dXJl",
                    "url": format!("{base}/{version}/GVMP-Launcher.exe"),
                }
            }
        }))
        .unwrap();
        assert_eq!(release.version.to_string(), version);
        assert_eq!(
            release.download_url(TARGET).unwrap().as_str(),
            gvmp_launcher_core::config::Config::embedded()
                .launcher_download(version)
                .unwrap()
        );
        assert_eq!(release.signature(TARGET).unwrap(), "c2lnbmF0dXJl");
    }

    #[test]
    fn reports_check_and_install_failures_separately() {
        assert_eq!(
            serde_json::to_value(UpdateStatus::CheckFailed).unwrap(),
            serde_json::json!({ "phase": "check_failed" })
        );
        assert_eq!(
            serde_json::to_value(UpdateStatus::DownloadFailed).unwrap(),
            serde_json::json!({ "phase": "download_failed" })
        );
        assert_eq!(
            serde_json::to_value(UpdateStatus::Failed).unwrap(),
            serde_json::json!({ "phase": "failed" })
        );
    }

    #[test]
    #[ignore = "requires the signed release artifacts"]
    fn verifies_signed_release() {
        let release = std::env::var_os("GVMP_RELEASE_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../release"));
        let manifest = fs::read(release.join("latest.json")).unwrap();
        let signature = fs::read_to_string(release.join("GVMP-Launcher.exe.sig")).unwrap();
        let bytes = fs::read(release.join("GVMP-Launcher.exe")).unwrap();
        let app = tauri::Builder::default()
            .any_thread()
            .plugin(tauri_plugin_updater::Builder::new().build())
            .build(tauri::generate_context!())
            .unwrap();
        let updater = app
            .updater_builder()
            .version_comparator(|current, release| release.version == current)
            .build()
            .unwrap();
        let update = updater
            .restore_update(serde_json::from_slice(&manifest).unwrap())
            .unwrap()
            .expect("update manifest version must match the launcher");
        assert_eq!(update.signature, signature.trim());
        assert_eq!(
            update.download_url.as_str(),
            gvmp_launcher_core::config::Config::embedded()
                .launcher_download(&update.version)
                .unwrap()
        );
        assert!(super::selfupdate::is_windows_program(&bytes));
        update.verify(&bytes).unwrap();
    }
}
