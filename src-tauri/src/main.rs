#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod settings;
mod transport;
mod updater;
mod webview_runtime;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gvmp_launcher_core::config::Config;
use gvmp_launcher_core::detect::discord::{self, DiscordAccount};
use gvmp_launcher_core::detect::voice_plugin::{self, TeamspeakLink};
use gvmp_launcher_core::detect::{self, Context, Detection};
use gvmp_launcher_core::install::CancelFlag;
use gvmp_launcher_core::model::{ComponentId, Settings};
use gvmp_launcher_core::platform::windows::WindowsPlatform;
use gvmp_launcher_core::platform::Platform;
use tauri::{Manager, UserAttentionType};

const DISCORD_ACCOUNT_TTL: Duration = Duration::from_secs(45);
const TEAMSPEAK_LINK_TTL: Duration = Duration::from_secs(3);
const TEAMSPEAK_ROUTE_MISSING_TTL: Duration = Duration::from_secs(300);

pub struct AppState {
    pub platform: WindowsPlatform,
    pub config: Config,
    pub transport: transport::HttpTransport,
    pub settings: Mutex<Settings>,
    pub settings_file: PathBuf,
    pub download_dir: String,
    pub installs: Mutex<HashMap<ComponentId, CancelFlag>>,
    pub game_started: tokio::sync::Mutex<bool>,
    pub launch_generation: AtomicU64,
    pub update_started: AtomicBool,
    pub update_settled: AtomicBool,
    pub update_download: std::sync::OnceLock<String>,
    pub discord_account: Mutex<Option<(Instant, DiscordAccount)>>,
    pub teamspeak_link: Mutex<Option<(Instant, Duration, TeamspeakLink)>>,
}

pub type Shared = Arc<AppState>;

impl AppState {
    pub fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    pub fn update_settings(&self, change: impl FnOnce(&mut Settings)) -> Result<Settings, String> {
        let mut settings = self.settings.lock().unwrap();
        let mut next = settings.clone();
        change(&mut next);
        settings::save(&self.settings_file, &next).map_err(|error| error.to_string())?;
        *settings = next;
        Ok(settings.clone())
    }

    pub fn discord_account(&self) -> DiscordAccount {
        let Some(application) = self.config.discord_application_id.as_deref() else {
            return DiscordAccount::Unknown;
        };
        let mut cached = self.discord_account.lock().unwrap();
        if let Some((at, account)) = cached.as_ref() {
            if at.elapsed() < DISCORD_ACCOUNT_TTL {
                return account.clone();
            }
        }
        let account = discord::account(&self.platform, application);
        *cached = Some((Instant::now(), account.clone()));
        account
    }

    pub fn teamspeak_link(&self) -> TeamspeakLink {
        let mut cached = self.teamspeak_link.lock().unwrap();
        if let Some((at, ttl, link)) = cached.as_ref() {
            if at.elapsed() < *ttl {
                return link.clone();
            }
        }
        let teamspeak = &self.config.teamspeak;
        let link = voice_plugin::teamspeak_link(&self.platform, teamspeak);
        let route_missing = link == TeamspeakLink::Unavailable
            && self.platform.local_port_open(teamspeak.voice_port);
        let ttl = if route_missing {
            TEAMSPEAK_ROUTE_MISSING_TTL
        } else {
            TEAMSPEAK_LINK_TTL
        };
        *cached = Some((Instant::now(), ttl, link.clone()));
        link
    }

    pub fn detect(&self) -> Detection {
        let settings = self.settings();
        detect::detect(&Context {
            platform: &self.platform,
            config: &self.config,
            settings: &settings,
        })
    }
}

pub(crate) fn focus_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.set_focus();
        let _ = window.request_user_attention(Some(UserAttentionType::Informational));
    }
}

fn main() {
    let context: tauri::Context = tauri::generate_context!();
    let version = context.package_info().version.to_string();
    if !webview_runtime::ensure(&context.config().identifier, &version) {
        return;
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(
            |app, _arguments, _directory| focus_main_window(app),
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let config = Config::embedded();
            let version = app.package_info().version.to_string();
            let settings_file = app.path().app_config_dir()?.join("settings.json");
            let download_dir = app.path().app_local_data_dir()?.join("downloads");
            let _ = std::fs::remove_dir_all(&download_dir);
            let state = AppState {
                platform: WindowsPlatform::new(),
                transport: transport::HttpTransport::new(&config, &version)?,
                config,
                settings: Mutex::new(settings::load(&settings_file)),
                settings_file,
                download_dir: download_dir.to_string_lossy().into_owned(),
                installs: Mutex::new(HashMap::new()),
                game_started: tokio::sync::Mutex::new(false),
                launch_generation: AtomicU64::new(0),
                update_started: AtomicBool::new(false),
                update_settled: AtomicBool::new(false),
                update_download: std::sync::OnceLock::new(),
                discord_account: Mutex::new(None),
                teamspeak_link: Mutex::new(None),
            };
            app.manage(Arc::new(state));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::install,
            commands::cancel_install,
            commands::run_action,
            commands::pick_gta_folder,
            commands::clear_gta_folder,
            commands::play,
            commands::open_link,
            commands::get_settings,
            commands::set_close_on_play,
            commands::set_auto_rejoin,
            commands::get_identity,
            commands::cancel_session,
            commands::close_game,
            commands::app_version,
            commands::minimize_window,
            commands::close_window,
            commands::start_update_check,
            updater::launcher_ready,
            commands::shortcut_offer,
            commands::create_desktop_shortcut,
            commands::dismiss_shortcut_offer,
        ])
        .run(context)
        .expect("failed to start the launcher");
}
