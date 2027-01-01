mod client_settings;

use std::sync::{Arc, Mutex};

pub use client_settings::ClientSettings;
use serde::Deserialize;

use crate::model::LinkKey;

const EMBEDDED: &str = include_str!("../../../launcher.config.json");

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub server: ServerConfig,
    pub teamspeak: TeamspeakServerConfig,
    pub allowed_hosts: Vec<String>,
    #[serde(default)]
    pub discord_application_id: Option<String>,
    pub fivem: InstallerConfig,
    pub teamspeak_client: InstallerConfig,
    pub discord: InstallerConfig,
    pub webview_runtime: InstallerConfig,
    pub voice_plugin: VoicePluginConfig,
    pub gta: GtaConfig,
    pub links: LinksConfig,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerConfig {
    pub client_settings: ClientSettings,
    #[serde(skip)]
    last_client_settings: Arc<Mutex<Option<ClientSettings>>>,
    pub name: String,
    pub connect_uri: String,
    #[serde(default)]
    pub connect_retries: u32,
    #[serde(default)]
    pub preconnect_endpoint: Option<String>,
    #[serde(default)]
    pub busy_markers: Vec<String>,
    #[serde(default)]
    pub restart_markers: Vec<String>,
    #[serde(default)]
    pub discord_rejection_marker: Option<String>,
    #[serde(default)]
    pub rejoin_spread_seconds: u32,
}

impl ServerConfig {
    pub(crate) fn settings_for_join(&self, live: Option<ClientSettings>) -> ClientSettings {
        let mut last = self.last_client_settings.lock().unwrap();
        if live.is_some() {
            *last = live;
        }
        last.as_ref().unwrap_or(&self.client_settings).clone()
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamspeakServerConfig {
    pub server_uri: String,
    pub voice_port: u16,
    #[serde(default)]
    pub identity_path: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallerConfig {
    pub url: String,
    pub file_name: String,
    pub publishers: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoicePluginConfig {
    #[serde(default)]
    pub channel: VoiceChannel,
    pub stable: VoiceRelease,
    pub beta: Option<VoiceRelease>,
    #[serde(default)]
    pub previous: Vec<VoiceRelease>,
    pub version_url: String,
    pub package_url: String,
    pub file_name: String,
    pub dll_name: String,
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VoiceChannel {
    #[default]
    Stable,
    Beta,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VoiceVersions {
    current_version: Option<String>,
    current_beta_version: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceRelease {
    pub version: String,
    pub sha256: String,
    pub dll_sha256: String,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum VoiceStage {
    Beta(u32),
    Stable,
}

impl VoiceRelease {
    fn version_key(&self) -> Option<([u32; 3], VoiceStage)> {
        let version = &self.version;
        if version.len() > 32 || version.contains('+') {
            return None;
        }
        let (base, stage) = match version.split_once("-beta-") {
            Some((base, n)) => (base, VoiceStage::Beta(n.parse().ok()?)),
            None => (version.as_str(), VoiceStage::Stable),
        };
        let mut parts = base.split('.');
        let mut numbers = [0; 3];
        for number in &mut numbers {
            *number = parts.next()?.parse().ok()?;
        }
        parts.next().is_none().then_some((numbers, stage))
    }

    pub fn is_valid(&self) -> bool {
        self.version_key().is_some()
            && [&self.sha256, &self.dll_sha256]
                .iter()
                .all(|hash| hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()))
    }

    pub fn is_older_than(&self, target: &Self) -> bool {
        self.version_key()
            .zip(target.version_key())
            .is_some_and(|(installed, wanted)| installed < wanted)
    }
}

impl VoicePluginConfig {
    pub fn target(&self) -> &VoiceRelease {
        match self.channel {
            VoiceChannel::Stable => &self.stable,
            VoiceChannel::Beta => self.beta.as_ref().unwrap_or(&self.stable),
        }
    }

    pub fn matches_manifest(&self, bytes: &[u8]) -> bool {
        let Ok(versions) = serde_json::from_slice::<VoiceVersions>(bytes) else {
            return false;
        };
        let announced = match self.channel {
            VoiceChannel::Stable => versions.current_version,
            VoiceChannel::Beta => versions.current_beta_version,
        };
        announced.as_deref() == Some(self.target().version.as_str())
    }

    fn releases(&self) -> impl Iterator<Item = &VoiceRelease> {
        std::iter::once(&self.stable)
            .chain(&self.beta)
            .chain(&self.previous)
    }

    pub fn identify(&self, hash: &str) -> Option<&VoiceRelease> {
        self.releases()
            .find(|release| release.is_valid() && release.dll_sha256.eq_ignore_ascii_case(hash))
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GtaConfig {
    pub steam_app_id: String,
    pub steam_enhanced_app_id: String,
    pub steam_install_uri: String,
    pub epic_uri: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinksConfig {
    pub website: String,
    pub discord: String,
    pub help: String,
    pub ticket: String,
    pub connections: String,
    pub download: String,
}

impl Config {
    pub fn embedded() -> Self {
        serde_json::from_str(EMBEDDED).expect("launcher.config.json is invalid")
    }

    pub fn link(&self, key: LinkKey) -> Option<&str> {
        Some(match key {
            LinkKey::Website => &self.links.website,
            LinkKey::Discord => &self.links.discord,
            LinkKey::Help => &self.links.help,
            LinkKey::Ticket => &self.links.ticket,
            LinkKey::Connections => &self.links.connections,
            LinkKey::Download => return None,
        })
    }

    pub fn launcher_download(&self, version: &str) -> Option<String> {
        let channel = launcher_channel(env!("CARGO_PKG_VERSION"))?;
        let suffix = format!("/{channel}/{{version}}/GVMP-Launcher.exe");
        if launcher_channel(version)? != channel || !self.links.download.ends_with(&suffix) {
            return None;
        }
        let url = self.links.download.replace("{version}", version);
        self.is_url_allowed(&url).then_some(url)
    }

    pub fn is_url_allowed(&self, url: &str) -> bool {
        match https_host(url) {
            Some(host) => self
                .allowed_hosts
                .iter()
                .any(|pattern| host_matches(pattern, &host)),
            None => false,
        }
    }
}

fn launcher_channel(version: &str) -> Option<&'static str> {
    let decimal = |part: &str| part.parse::<u64>().is_ok_and(|n| n.to_string() == part);
    let (base, channel) = match version.split_once("-beta.") {
        Some((base, n)) if n != "0" && decimal(n) => (base, "beta"),
        Some(_) => return None,
        None => (version, "stable"),
    };
    let mut parts = base.split('.');
    for _ in 0..3 {
        if !decimal(parts.next()?) {
            return None;
        }
    }
    parts.next().is_none().then_some(channel)
}

pub fn https_host(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    let host = match authority.rsplit_once(':') {
        Some((host, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => host,
        Some(_) => return None,
        None => authority,
    };
    let valid = !host.is_empty()
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-');
    valid.then(|| host.to_ascii_lowercase())
}

fn host_matches(pattern: &str, host: &str) -> bool {
    let pattern = pattern.to_ascii_lowercase();
    match pattern.strip_prefix("*.") {
        Some(suffix) => host
            .strip_suffix(suffix)
            .is_some_and(|head| head.ends_with('.') && head.len() > 1),
        None => pattern == host,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_config_is_valid_and_self_consistent() {
        let config = Config::embedded();
        assert_eq!(config.server.connect_uri, "fivem://connect/gig.gvmp.de");
        assert!(crate::platform::shell_target_supported(
            &config.server.connect_uri
        ));
        assert_eq!(config.teamspeak.server_uri, "ts3server://voice.gvmp.de");
        assert_eq!(config.server.connect_retries, 2);
        assert_eq!(
            config.server.preconnect_endpoint.as_deref(),
            Some("gig.gvmp.de:30120")
        );
        assert_eq!(
            config.teamspeak.identity_path.as_deref(),
            Some("/teamspeak-id")
        );
        assert!(config
            .discord_application_id
            .as_deref()
            .is_some_and(|id| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit())));
        assert!(!config.server.restart_markers.is_empty());
        assert!(!config.server.busy_markers.is_empty());
        assert!(config.server.discord_rejection_marker.is_some());
        assert!(config.is_url_allowed(&config.fivem.url));
        assert!(config.is_url_allowed(&config.teamspeak_client.url));
        assert!(config.is_url_allowed(&config.discord.url));
        assert!(config.is_url_allowed(&config.webview_runtime.url));
        assert!(config.link(LinkKey::Download).is_none());
        assert!(config.links.connections.starts_with("https://"));
        let plugin = &config.voice_plugin;
        for release in plugin.releases() {
            assert!(release.is_valid());
            assert_eq!(
                plugin.identify(&release.dll_sha256).unwrap().version,
                release.version
            );
            assert!(
                config.is_url_allowed(&plugin.package_url.replace("{version}", &release.version))
            );
        }
        assert!(config.is_url_allowed(&plugin.version_url));
        assert!(config.voice_plugin.package_url.contains("{version}"));
        assert!(config.voice_plugin.file_name.contains("{version}"));
    }

    #[test]
    fn rejects_invalid_fivem_settings_before_writing() {
        let mut settings = Config::embedded().server.client_settings;
        assert!(settings.ini_entries().is_some());
        settings.pure_level = 0;
        assert!(settings.ini_entries().is_none());
        settings.pure_level = 2;
        assert!(settings.ini_entries().is_some());
        settings.pool_sizes_increase.insert("Bad\nName".into(), 5);
        assert!(settings.ini_entries().is_none());
    }

    #[test]
    fn recognizes_only_canonical_launcher_versions() {
        assert_eq!(launcher_channel("1.0.0"), Some("stable"));
        assert_eq!(launcher_channel("1.1.0-beta.12"), Some("beta"));
        for invalid in [
            "",
            "v0.1.1",
            "1.2",
            "1.2.3.4",
            "1.0.01",
            "1.0.0+build",
            "1.0.0-rc.1",
            "1.0.0-beta.",
            "1.0.0-beta.0",
            "1.0.0-beta.01",
            "1.0.0-beta.1.2",
            "1.0.0-beta.1+build",
            "1.0.0-beta.1/other",
            "1.0.0/other",
            "../stable",
        ] {
            assert!(launcher_channel(invalid).is_none(), "{invalid}");
        }
    }

    #[test]
    fn resolves_only_launcher_downloads_for_the_compiled_channel() {
        let mut config = Config::embedded();
        let (channel, version, other) = if env!("CARGO_PKG_VERSION_PRE").is_empty() {
            ("stable", "1.0.1", "1.1.0-beta.1")
        } else {
            ("beta", "1.1.0-beta.1", "1.0.1")
        };
        assert_eq!(
            config.launcher_download(version),
            Some(format!(
                "https://cdn.gvmp.de/s/live/launcher/{channel}/{version}/GVMP-Launcher.exe"
            ))
        );
        assert!(config.launcher_download(other).is_none());
        let template = config.links.download.clone();
        config.links.download = template.replace(channel, launcher_channel(other).unwrap());
        assert!(config.launcher_download(version).is_none());
        config.links.download = template;
        config.allowed_hosts.clear();
        assert!(config.launcher_download(version).is_none());
    }

    #[test]
    fn validates_voice_versions_and_orders_beta_builds_numerically() {
        let mut older = Config::embedded().voice_plugin.stable;
        let mut newer = older.clone();
        older.version = "1.2.6-beta-9".into();
        newer.version = "1.2.6-beta-10".into();
        assert!(older.is_older_than(&newer));
        older.version = "1.2.6".into();
        assert!(newer.is_older_than(&older));
        for bad in [
            "../evil",
            "1.2.5/../../x",
            "1.2.5?x=1",
            "",
            "1..2",
            "1.2.5-beta-",
            "1.2.5+revision",
        ] {
            older.version = bad.into();
            assert!(!older.is_valid(), "{bad}");
        }
        newer.sha256 = "abcd".into();
        assert!(!newer.is_valid());
    }

    #[test]
    fn allows_only_listed_https_hosts() {
        let config = Config::embedded();
        assert!(config.is_url_allowed("https://content.cfx.re/mirrors/client_download/FiveM.exe"));
        assert!(
            config.is_url_allowed("https://stable.dl2.discordapp.net/distro/app/DiscordSetup.exe")
        );
        assert!(!config.is_url_allowed("http://content.cfx.re/FiveM.exe"));
        assert!(config.is_url_allowed(
            "https://msedge.sf.dl.delivery.mp.microsoft.com/filestreamingservice/files/x/MicrosoftEdgeWebview2Setup.exe"
        ));
        assert!(!config.is_url_allowed("https://microsoft.com/x"));
        assert!(!config.is_url_allowed("https://discordapp.net/x"));
        assert!(!config.is_url_allowed("https://evil-discordapp.net/x"));
        assert!(!config.is_url_allowed("https://content.cfx.re.evil.example/FiveM.exe"));
        assert!(!config.is_url_allowed("https://discord.com@evil.example/x"));
        assert!(!config.is_url_allowed("https://evil.example/?https://discord.com"));
    }

    #[test]
    fn extracts_host_without_port() {
        assert_eq!(
            https_host("https://CDN.gvmp.de:443/a"),
            Some("cdn.gvmp.de".to_string())
        );
        assert_eq!(https_host("https://host:abc/a"), None);
        assert_eq!(https_host("ftp://host/a"), None);
    }
}
