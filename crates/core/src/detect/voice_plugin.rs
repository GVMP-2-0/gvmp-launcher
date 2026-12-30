use std::sync::Mutex;
use std::time::SystemTime;

use serde::Serialize;

use super::teamspeak::TeamspeakInfo;
use crate::config::{Config, TeamspeakServerConfig};
use crate::model::{Action, ComponentId, ComponentState, Reason, VoiceVersion};
use crate::platform::{KnownDir, Platform};
use crate::winpath;

const PACKAGE_INSTALLER: &str = "package_inst.exe";
const UNIQUE_ID_LENGTH: usize = 28;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum TeamspeakLink {
    Connected { uid: String },
    NotConnected,
    Unavailable,
}

pub fn is_unique_id(uid: &str) -> bool {
    let bytes = uid.as_bytes();
    bytes.len() == UNIQUE_ID_LENGTH
        && bytes[UNIQUE_ID_LENGTH - 1] == b'='
        && bytes[..UNIQUE_ID_LENGTH - 1]
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/'))
}

fn parse_link(body: &str) -> TeamspeakLink {
    let json = body
        .find('{')
        .zip(body.rfind('}'))
        .and_then(|(start, end)| body.get(start..=end))
        .and_then(|text| serde_json::from_str::<serde_json::Value>(text).ok());
    let Some(json) = json else {
        return TeamspeakLink::Unavailable;
    };
    match json["connected"].as_bool() {
        Some(true) => match json["uid"].as_str().filter(|uid| is_unique_id(uid)) {
            Some(uid) => TeamspeakLink::Connected {
                uid: uid.to_string(),
            },
            None => TeamspeakLink::Unavailable,
        },
        Some(false) => TeamspeakLink::NotConnected,
        None => TeamspeakLink::Unavailable,
    }
}

pub fn teamspeak_link(platform: &dyn Platform, config: &TeamspeakServerConfig) -> TeamspeakLink {
    let Some(path) = &config.identity_path else {
        return TeamspeakLink::Unavailable;
    };
    match platform.local_get(config.voice_port, path) {
        Some(reply) if reply.status == 200 => parse_link(&reply.body),
        _ => TeamspeakLink::Unavailable,
    }
}

#[derive(Debug, Clone, Default)]
pub struct VoiceInfo {
    pub dll: Option<String>,
    pub package_installer: Option<String>,
    pub teamspeak_found: bool,
    pub version: Option<VoiceVersion>,
    pub update_reason: Option<Reason>,
}

impl VoiceInfo {
    pub fn state(&self) -> ComponentState {
        if !self.teamspeak_found {
            return ComponentState::blocked(ComponentId::VoicePlugin, Reason::NeedsTeamspeak);
        }
        let mut state = match &self.dll {
            Some(dll) => ComponentState::ready(ComponentId::VoicePlugin, dll.clone()),
            None => ComponentState::missing(ComponentId::VoicePlugin, vec![Action::Install]),
        };
        state.voice_version = self.version.clone();
        if let Some(reason) = self.update_reason {
            state.reason = Some(reason);
            state.actions = vec![Action::Install];
        }
        state
    }
}

struct CachedDll {
    path: String,
    modified: SystemTime,
    size: u64,
    hash: String,
}

fn dll_hash(platform: &dyn Platform, path: &str) -> Option<String> {
    static CACHE: Mutex<Option<CachedDll>> = Mutex::new(None);
    let (Some(modified), Some(size)) = (platform.file_modified(path), platform.file_len(path))
    else {
        return platform.sha256_file(path);
    };
    let mut cached = CACHE.lock().unwrap();
    if let Some(entry) = cached.as_ref() {
        if entry.path == path && entry.modified == modified && entry.size == size {
            return Some(entry.hash.clone());
        }
    }
    let hash = platform.sha256_file(path)?;
    *cached = Some(CachedDll {
        path: path.into(),
        modified,
        size,
        hash: hash.clone(),
    });
    Some(hash)
}

pub fn detect(platform: &dyn Platform, config: &Config, teamspeak: &TeamspeakInfo) -> VoiceInfo {
    let Some(teamspeak_dir) = &teamspeak.dir else {
        return VoiceInfo::default();
    };
    let plugin_dirs = [
        platform
            .known_dir(KnownDir::RoamingAppData)
            .map(|dir| winpath::join(&dir, "TS3Client\\plugins")),
        Some(winpath::join(teamspeak_dir, "config\\plugins")),
    ];
    let dll = plugin_dirs
        .into_iter()
        .flatten()
        .map(|dir| winpath::join(&dir, &config.voice_plugin.dll_name))
        .find(|dll| platform.file_exists(dll));
    let package_installer = Some(winpath::join(teamspeak_dir, PACKAGE_INSTALLER))
        .filter(|exe| platform.file_exists(exe));
    let target = config.voice_plugin.target();
    let installed = dll
        .as_deref()
        .and_then(|path| dll_hash(platform, path))
        .and_then(|hash| config.voice_plugin.identify(&hash));
    let update_reason = match installed {
        Some(release) if release.is_older_than(target) => Some(Reason::VoiceUpdateAvailable),
        None if dll.is_some() => Some(Reason::VoiceVersionUnknown),
        _ => None,
    };
    VoiceInfo {
        dll,
        package_installer,
        teamspeak_found: true,
        version: Some(VoiceVersion {
            installed: installed.map(|release| release.version.clone()),
            target: target.version.clone(),
        }),
        update_reason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::{fixtures, teamspeak};
    use crate::model::Status;
    use crate::platform::fake::FakePlatform;

    fn run(platform: &FakePlatform) -> VoiceInfo {
        detect(platform, &Config::embedded(), &teamspeak::detect(platform))
    }

    const UID: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAA=";

    fn link(platform: &FakePlatform) -> TeamspeakLink {
        teamspeak_link(platform, &Config::embedded().teamspeak)
    }

    #[test]
    fn reads_the_teamspeak_identity_from_the_plugin() {
        let connected = FakePlatform::new().port(15340).local(
            15340,
            "/teamspeak-id",
            &format!("{{\"connected\":true,\"uid\":\"{UID}\"}}"),
        );
        assert_eq!(
            link(&connected),
            TeamspeakLink::Connected {
                uid: UID.to_string()
            }
        );
        let elsewhere = FakePlatform::new().port(15340).local(
            15340,
            "/teamspeak-id",
            "{\"connected\":false,\"uid\":\"\"}",
        );
        assert_eq!(link(&elsewhere), TeamspeakLink::NotConnected);
    }

    #[test]
    fn older_plugins_and_broken_answers_count_as_unavailable() {
        assert_eq!(link(&FakePlatform::new()), TeamspeakLink::Unavailable);
        assert_eq!(
            link(&FakePlatform::new().port(15340)),
            TeamspeakLink::Unavailable
        );
        for body in [
            "",
            "not json",
            "{\"connected\":\"yes\"}",
            "{\"connected\":true,\"uid\":\"short=\"}",
            "{\"connected\":true,\"uid\":\"AAAAAAAAAAAAAAAAAAAAAAAA<b>=\"}",
        ] {
            let platform = FakePlatform::new()
                .port(15340)
                .local(15340, "/teamspeak-id", body);
            assert_eq!(link(&platform), TeamspeakLink::Unavailable, "{body}");
        }
    }

    #[test]
    fn accepts_a_chunked_answer_around_the_json() {
        let platform = FakePlatform::new().port(15340).local(
            15340,
            "/teamspeak-id",
            "1e\r\n{\"connected\":false,\"uid\":\"\"}\r\n0\r\n\r\n",
        );
        assert_eq!(link(&platform), TeamspeakLink::NotConnected);
    }

    #[test]
    fn blocked_without_teamspeak_even_if_dll_is_left_over() {
        let platform = fixtures::with_voice_plugin(FakePlatform::new());
        let state = run(&platform).state();
        assert_eq!(state.status, Status::Blocked);
        assert_eq!(state.reason, Some(Reason::NeedsTeamspeak));
    }

    #[test]
    fn missing_with_teamspeak_offers_install() {
        let platform = fixtures::with_teamspeak(FakePlatform::new());
        let info = run(&platform);
        assert_eq!(
            info.package_installer.as_deref(),
            Some("C:\\Program Files\\TeamSpeak 3 Client\\package_inst.exe")
        );
        let state = info.state();
        assert_eq!(state.status, Status::Missing);
        assert_eq!(state.actions, vec![Action::Install]);
    }

    #[test]
    fn detects_plugin_in_roaming_profile() {
        let platform = fixtures::with_voice_plugin(fixtures::with_teamspeak(FakePlatform::new()));
        let info = run(&platform);
        assert_eq!(info.dll, Some(fixtures::voice_dll()));
        assert_eq!(info.state().status, Status::Ready);
        assert_eq!(info.state().reason, Some(Reason::VoiceVersionUnknown));
        assert_eq!(info.state().actions, [Action::Install]);
        assert_eq!(info.state().voice_version.unwrap().installed, None);
    }

    #[test]
    fn identifies_releases_without_blocking_older_builds_or_offering_a_downgrade() {
        use crate::config::VoiceChannel;
        let mut config = Config::embedded();
        let platform =
            || fixtures::with_voice_plugin(fixtures::with_teamspeak(FakePlatform::new()));
        for release in &config.voice_plugin.previous {
            let old = platform().hash(&fixtures::voice_dll(), &release.dll_sha256);
            let update = run(&old).state();
            assert!(update.is_ready());
            assert_eq!(update.reason, Some(Reason::VoiceUpdateAvailable));
            assert_eq!(update.actions, [Action::Install]);
            let version = update.voice_version.unwrap();
            assert_eq!(version.installed.as_deref(), Some(release.version.as_str()));
            assert_eq!(version.target, "1.3.0");
        }
        let recent = platform().hash(
            &fixtures::voice_dll(),
            &config.voice_plugin.stable.dll_sha256.to_uppercase(),
        );
        let teamspeak = teamspeak::detect(&recent);
        config.voice_plugin.beta = Some(config.voice_plugin.previous[0].clone());
        for channel in [VoiceChannel::Stable, VoiceChannel::Beta] {
            config.voice_plugin.channel = channel;
            let state = detect(&recent, &config, &teamspeak).state();
            assert!(state.is_ready());
            assert_eq!(state.reason, None);
            assert!(state.actions.is_empty());
            assert_eq!(
                state.voice_version.unwrap().installed.as_deref(),
                Some("1.3.0")
            );
        }
    }

    #[test]
    fn detects_plugin_in_portable_config_folder() {
        let platform = fixtures::with_teamspeak(FakePlatform::new()).file(&format!(
            "{}\\config\\plugins\\GVMP-Voice_win64.dll",
            fixtures::TS_DIR
        ));
        assert!(run(&platform).dll.is_some());
    }
}
