use std::sync::atomic::Ordering;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gvmp_launcher_core::detect::discord::DiscordAccount;
use gvmp_launcher_core::detect::gta::{self, FolderError};
use gvmp_launcher_core::detect::voice_plugin::TeamspeakLink;
use gvmp_launcher_core::detect::Context;
use gvmp_launcher_core::install::{self, CancelFlag, InstallContext, InstallError, Phase};
use gvmp_launcher_core::launch::{self, Attention, PlayOutcome};
use gvmp_launcher_core::model::{Action, ComponentId, LauncherState, LinkKey, Settings};
use gvmp_launcher_core::platform::Platform;
use gvmp_launcher_core::reconnect::{self, SessionEvent, WatchOptions, WatchOutcome};
use gvmp_launcher_core::shortcut;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

use crate::{focus_main_window, updater, Shared};

const PROGRESS_INTERVAL: Duration = Duration::from_millis(120);
const UPDATE_SETTLE_TIMEOUT: Duration = Duration::from_secs(60);
const UPDATE_SETTLE_POLL: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, Serialize)]
pub struct Identity {
    pub discord: DiscordAccount,
    pub teamspeak: TeamspeakLink,
}

fn spread_ms(seconds: u32) -> u64 {
    let limit = u64::from(seconds) * 1000;
    if limit == 0 {
        return 0;
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.subsec_nanos())
        .unwrap_or(0);
    u64::from(nanos) % (limit + 1)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PickResult {
    Saved,
    Cancelled,
    EnhancedOnly,
    NotGta,
}

async fn blocking<T: Send + 'static>(
    task: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(task)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn get_state(state: State<'_, Shared>) -> Result<LauncherState, String> {
    let shared = state.inner().clone();
    blocking(move || shared.detect().launcher_state()).await
}

#[tauri::command]
pub async fn install(
    app: AppHandle,
    state: State<'_, Shared>,
    id: ComponentId,
) -> Result<(), InstallError> {
    let shared = state.inner().clone();
    let cancel = CancelFlag::default();
    {
        let _launch = shared
            .game_started
            .try_lock()
            .map_err(|_| InstallError::InstallerFailed("launcher busy".to_string()))?;
        let mut installs = shared.installs.lock().unwrap();
        if installs.contains_key(&id) {
            return Err(InstallError::InstallerFailed("already running".to_string()));
        }
        installs.insert(id, cancel.clone());
    }
    let worker = shared.clone();
    let result = blocking(move || {
        let detection = worker.detect();
        let ctx = InstallContext {
            platform: &worker.platform,
            config: &worker.config,
            transport: &worker.transport,
            download_dir: &worker.download_dir,
        };
        let mut last_emit: Option<Instant> = None;
        install::install(&ctx, &detection, id, &cancel, &mut |progress| {
            let finished = progress.total == Some(progress.received);
            let due = last_emit.is_none_or(|at| at.elapsed() >= PROGRESS_INTERVAL);
            if progress.phase != Phase::Downloading || finished || due {
                last_emit = Some(Instant::now());
                let _ = app.emit("install-progress", &progress);
            }
        })
    })
    .await
    .unwrap_or_else(|error| Err(InstallError::InstallerFailed(error)));
    shared.installs.lock().unwrap().remove(&id);
    if result.is_ok() && matches!(id, ComponentId::Teamspeak | ComponentId::VoicePlugin) {
        *shared.teamspeak_link.lock().unwrap() = None;
    }
    result
}

#[tauri::command]
pub fn cancel_install(state: State<'_, Shared>, id: ComponentId) {
    if let Some(cancel) = state.installs.lock().unwrap().get(&id) {
        cancel.cancel();
    }
}

#[tauri::command]
pub async fn run_action(
    state: State<'_, Shared>,
    id: ComponentId,
    action: Action,
) -> Result<(), String> {
    let shared = state.inner().clone();
    blocking(move || {
        let settings = shared.settings();
        let ctx = Context {
            platform: &shared.platform,
            config: &shared.config,
            settings: &settings,
        };
        let detection = gvmp_launcher_core::detect::detect(&ctx);
        launch::run_action(&ctx, &detection, id, action).map_err(|error| error.to_string())
    })
    .await?
}

#[tauri::command]
pub async fn pick_gta_folder(
    app: AppHandle,
    state: State<'_, Shared>,
) -> Result<PickResult, String> {
    let shared = state.inner().clone();
    blocking(move || {
        let mut dialog = app.dialog().file().set_title("GTA-V-Ordner wählen");
        if let Some(window) = app.get_webview_window("main") {
            dialog = dialog.set_parent(&window);
        }
        let Some(folder) = dialog.blocking_pick_folder() else {
            return Ok(PickResult::Cancelled);
        };
        let folder = folder.into_path().map_err(|error| error.to_string())?;
        match gta::validate_folder(&shared.platform, &folder.to_string_lossy()) {
            Ok(dir) => {
                shared.update_settings(|settings| settings.gta_path = Some(dir))?;
                Ok(PickResult::Saved)
            }
            Err(FolderError::EnhancedOnly) => Ok(PickResult::EnhancedOnly),
            Err(FolderError::NotGta) => Ok(PickResult::NotGta),
        }
    })
    .await?
}

#[tauri::command]
pub fn clear_gta_folder(state: State<'_, Shared>) -> Result<Settings, String> {
    state.update_settings(|settings| settings.gta_path = None)
}

#[tauri::command]
pub async fn play(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, Shared>,
    ignore: Vec<Attention>,
) -> Result<PlayOutcome, String> {
    let shared = state.inner().clone();
    let mut game_started = shared
        .game_started
        .try_lock()
        .map_err(|_| "launcher busy")?;
    let generation = shared.launch_generation.fetch_add(1, Ordering::SeqCst) + 1;
    let worker = shared.clone();
    let emitter = app.clone();
    let result = blocking(move || {
        let settings = worker.settings();
        let ctx = Context {
            platform: &worker.platform,
            config: &worker.config,
            settings: &settings,
        };
        let detection = gvmp_launcher_core::detect::detect(&ctx);
        let game_dir = detection.fivem.dir().map(str::to_string);
        let logs = reconnect::logs_dir(&detection);
        let mark = logs
            .as_deref()
            .map(|dir| reconnect::mark(&worker.platform, dir));
        let outcome = launch::play(&ctx, &ignore, &mut |step| {
            let _ = emitter.emit("play-step", step);
        })
        .map_err(|error| error.to_string())?;
        Ok::<_, String>((outcome, logs.zip(mark).zip(game_dir)))
    })
    .await;
    let (outcome, watch) = result??;
    if outcome != PlayOutcome::Started {
        return Ok(outcome);
    }
    *game_started = true;
    drop(game_started);

    let _ = window.minimize();
    let settings = shared.settings();
    let close = settings.close_on_play;
    let follow = settings.follows_session();
    let retries = shared.config.server.connect_retries;
    let prepared = shared.config.server.preconnect_endpoint.is_some();
    match watch {
        Some(((logs, mark), game_dir)) if retries > 0 || prepared || follow => {
            let watcher = shared.clone();
            tauri::async_runtime::spawn_blocking(move || {
                let current = || watcher.launch_generation.load(Ordering::SeqCst) == generation;
                let ctx = Context {
                    platform: &watcher.platform,
                    config: &watcher.config,
                    settings: &settings,
                };
                let options = WatchOptions {
                    max_retries: retries,
                    game_dir: follow.then_some(game_dir.as_str()),
                    spread_ms: spread_ms(watcher.config.server.rejoin_spread_seconds),
                };
                let mut rejoining = false;
                let outcome =
                    reconnect::watch(&ctx, &logs, mark, &options, &current, &mut |event| {
                        match event {
                            SessionEvent::Lost { .. } => {
                                rejoining = true;
                                focus_main_window(&app);
                            }
                            SessionEvent::Connected if rejoining => {
                                rejoining = false;
                                let _ = window.minimize();
                            }
                            _ => {}
                        }
                        let _ = app.emit("session-event", event);
                    });
                if !current() {
                    return;
                }
                let needs_attention = matches!(
                    outcome,
                    WatchOutcome::DiscordMissing
                        | WatchOutcome::StillRejected
                        | WatchOutcome::OtherError
                        | WatchOutcome::StartFailed
                        | WatchOutcome::TimedOut
                        | WatchOutcome::CloseBlocked
                        | WatchOutcome::ServerUnreachable
                        | WatchOutcome::GaveUp
                );
                if needs_attention {
                    focus_main_window(&app);
                }
                let _ = app.emit("session-ended", outcome);
                if close && !needs_attention {
                    app.exit(0);
                }
            });
        }
        _ if close => app.exit(0),
        _ => {}
    }
    Ok(outcome)
}

#[tauri::command]
pub fn cancel_session(state: State<'_, Shared>) {
    state.launch_generation.fetch_add(1, Ordering::SeqCst);
}

#[tauri::command]
pub async fn close_game(state: State<'_, Shared>) -> Result<bool, String> {
    let shared = state.inner().clone();
    blocking(move || {
        shared.launch_generation.fetch_add(1, Ordering::SeqCst);
        let detection = shared.detect();
        match detection.fivem.dir() {
            Some(dir) if detection.fivem.installed => reconnect::close_game(&shared.platform, dir),
            _ => false,
        }
    })
    .await
}

#[tauri::command]
pub async fn get_identity(state: State<'_, Shared>) -> Result<Identity, String> {
    let shared = state.inner().clone();
    blocking(move || Identity {
        discord: shared.discord_account(),
        teamspeak: shared.teamspeak_link(),
    })
    .await
}

#[tauri::command]
pub fn open_link(state: State<'_, Shared>, key: LinkKey) -> Result<(), String> {
    let url = match key {
        LinkKey::Download => state.update_download.get().map(String::as_str),
        _ => state.config.link(key),
    }
    .ok_or("Download unavailable")?;
    state
        .platform
        .open_uri(url)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn get_settings(state: State<'_, Shared>) -> Settings {
    state.settings()
}

#[tauri::command]
pub fn set_close_on_play(state: State<'_, Shared>, value: bool) -> Result<Settings, String> {
    state.update_settings(|settings| settings.close_on_play = value)
}

#[tauri::command]
pub fn set_auto_rejoin(state: State<'_, Shared>, value: bool) -> Result<Settings, String> {
    state.update_settings(|settings| settings.auto_rejoin = value)
}

#[tauri::command]
pub fn app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

#[tauri::command]
pub fn minimize_window(window: WebviewWindow) {
    let _ = window.minimize();
}

#[tauri::command]
pub fn close_window(window: WebviewWindow) {
    let _ = window.close();
}

#[tauri::command]
pub fn start_update_check(app: AppHandle, state: State<'_, Shared>) {
    if !state.update_started.swap(true, Ordering::SeqCst) {
        updater::spawn(app);
    }
}

fn program_path(app: &AppHandle) -> Result<String, String> {
    tauri::process::current_binary(&app.env())
        .map(|path| path.to_string_lossy().into_owned())
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn shortcut_offer(app: AppHandle, state: State<'_, Shared>) -> Result<bool, String> {
    let shared = state.inner().clone();
    let deadline = Instant::now() + UPDATE_SETTLE_TIMEOUT;
    while !shared.update_settled.load(Ordering::SeqCst) {
        if Instant::now() >= deadline {
            return Ok(false);
        }
        tokio::time::sleep(UPDATE_SETTLE_POLL).await;
    }
    let exe = program_path(&app)?;
    let name = app.package_info().name.clone();
    blocking(move || shortcut::should_offer(&shared.platform, &shared.settings(), &exe, &name))
        .await
}

#[tauri::command]
pub async fn create_desktop_shortcut(
    app: AppHandle,
    state: State<'_, Shared>,
) -> Result<(), String> {
    let shared = state.inner().clone();
    let exe = program_path(&app)?;
    let name = app.package_info().name.clone();
    shared.update_settings(|settings| settings.shortcut_offered = true)?;
    blocking(move || {
        shortcut::create(&shared.platform, &exe, &name).map_err(|error| error.to_string())
    })
    .await?
}

#[tauri::command]
pub fn dismiss_shortcut_offer(state: State<'_, Shared>) -> Result<(), String> {
    state
        .update_settings(|settings| settings.shortcut_offered = true)
        .map(|_| ())
}
