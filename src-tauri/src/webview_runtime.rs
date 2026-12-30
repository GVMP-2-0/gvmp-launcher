use std::time::Duration;

use gvmp_launcher_core::config::Config;
use gvmp_launcher_core::install::{self, InstallContext};
use gvmp_launcher_core::platform::windows::{self, WindowsPlatform};
use gvmp_launcher_core::platform::{KnownDir, Platform};
use gvmp_launcher_core::winpath;

use crate::transport::HttpTransport;

const TITLE: &str = "GVMP Launcher";
const MISSING: &str = "Auf deinem PC fehlt eine Windows-Komponente von Microsoft (Edge WebView2 Runtime). Ohne sie kann der Launcher sein Fenster nicht anzeigen.\n\nMit „OK“ lädt der Launcher sie jetzt direkt von Microsoft und richtet sie ein. Das dauert meist weniger als eine Minute.";
const FAILED: &str = "Die Windows-Komponente konnte nicht eingerichtet werden.\n\nMit „OK“ öffnet sich dein Browser und lädt die Datei direkt von Microsoft. Starte sie und öffne danach den Launcher erneut.";
const DOWNLOADS: &str = "downloads";
const SETTLE_ATTEMPTS: u32 = 20;
const SETTLE_INTERVAL: Duration = Duration::from_millis(500);

fn installed() -> bool {
    tauri::webview_version().is_ok()
}

fn install(platform: &WindowsPlatform, config: &Config, identifier: &str, version: &str) -> bool {
    let Some(local) = platform.known_dir(KnownDir::LocalAppData) else {
        return false;
    };
    let Ok(transport) = HttpTransport::new(config, version) else {
        return false;
    };
    let download_dir = winpath::join(&winpath::join(&local, identifier), DOWNLOADS);
    let ctx = InstallContext {
        platform,
        config,
        transport: &transport,
        download_dir: &download_dir,
    };
    if install::install_webview_runtime(&ctx).is_err() {
        return false;
    }
    for _ in 0..SETTLE_ATTEMPTS {
        if installed() {
            return true;
        }
        std::thread::sleep(SETTLE_INTERVAL);
    }
    false
}

pub fn ensure(identifier: &str, version: &str) -> bool {
    if installed() {
        return true;
    }
    if !windows::confirm(TITLE, MISSING) {
        return false;
    }
    let platform = WindowsPlatform::new();
    let config = Config::embedded();
    if install(&platform, &config, identifier, version) {
        return true;
    }
    if windows::confirm(TITLE, FAILED) {
        let _ = platform.open_uri(&config.webview_runtime.url);
    }
    false
}
