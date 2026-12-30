use serde::Serialize;

use crate::model::{Action, ComponentId, ComponentState};
use crate::platform::{KnownDir, Platform};
use crate::winpath;

const FLAVORS: [&str; 3] = ["Discord", "DiscordPTB", "DiscordCanary"];
const IPC_SLOTS: u8 = 10;
const FRAME_HEADER_BYTES: usize = 8;
const OPCODE_HANDSHAKE: u32 = 0;
const OPCODE_FRAME: u32 = 1;
const NAME_LIMIT: usize = 48;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum DiscordAccount {
    SignedIn { name: String },
    SignedOut,
    Unknown,
}

#[derive(Debug, Clone, Default)]
pub struct DiscordInfo {
    pub dir: Option<String>,
    pub update_exe: Option<String>,
    pub exe_name: Option<String>,
}

impl DiscordInfo {
    pub fn state(&self) -> ComponentState {
        match &self.dir {
            Some(dir) => ComponentState::ready(ComponentId::Discord, dir.clone()),
            None => ComponentState::missing(ComponentId::Discord, vec![Action::Install]),
        }
    }
}

fn pipe_name(slot: u8) -> String {
    format!("discord-ipc-{slot}")
}

pub fn is_running(platform: &dyn Platform) -> bool {
    (0..IPC_SLOTS).any(|slot| platform.pipe_exists(&pipe_name(slot)))
}

pub fn handshake_frame(application_id: &str) -> Vec<u8> {
    let payload = serde_json::json!({ "v": 1, "client_id": application_id }).to_string();
    let mut frame = Vec::with_capacity(FRAME_HEADER_BYTES + payload.len());
    frame.extend_from_slice(&OPCODE_HANDSHAKE.to_le_bytes());
    frame.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    frame.extend_from_slice(payload.as_bytes());
    frame
}

pub fn parse_reply(frame: &[u8]) -> DiscordAccount {
    let (Some(opcode), Some(payload)) = (frame.get(..4), frame.get(FRAME_HEADER_BYTES..)) else {
        return DiscordAccount::Unknown;
    };
    if opcode != OPCODE_FRAME.to_le_bytes().as_slice() {
        return DiscordAccount::Unknown;
    }
    let Ok(message) = serde_json::from_slice::<serde_json::Value>(payload) else {
        return DiscordAccount::Unknown;
    };
    if message["evt"] != "READY" {
        return DiscordAccount::Unknown;
    }
    let user = &message["data"]["user"];
    let id = user["id"].as_str().unwrap_or_default();
    if id.is_empty() || id == "0" {
        return DiscordAccount::SignedOut;
    }
    let name = ["global_name", "username"]
        .iter()
        .filter_map(|key| user[*key].as_str())
        .map(|name| {
            name.chars()
                .filter(|character| !character.is_control())
                .take(NAME_LIMIT)
                .collect::<String>()
        })
        .find(|name| !name.trim().is_empty())
        .unwrap_or_else(|| id.to_string());
    DiscordAccount::SignedIn { name }
}

pub fn account(platform: &dyn Platform, application_id: &str) -> DiscordAccount {
    let Some(pipe) = (0..IPC_SLOTS)
        .map(pipe_name)
        .find(|name| platform.pipe_exists(name))
    else {
        return DiscordAccount::Unknown;
    };
    platform
        .pipe_exchange(&pipe, &handshake_frame(application_id))
        .map_or(DiscordAccount::Unknown, |frame| parse_reply(&frame))
}

pub fn detect(platform: &dyn Platform) -> DiscordInfo {
    let Some(local) = platform.known_dir(KnownDir::LocalAppData) else {
        return DiscordInfo::default();
    };
    for flavor in FLAVORS {
        let dir = winpath::join(&local, flavor);
        let update_exe = winpath::join(&dir, "Update.exe");
        if !platform.file_exists(&update_exe) {
            continue;
        }
        let exe_name = format!("{flavor}.exe");
        let has_app = platform.list_dir(&dir).into_iter().any(|entry| {
            entry.to_ascii_lowercase().starts_with("app-")
                && platform.file_exists(&winpath::join(&winpath::join(&dir, &entry), &exe_name))
        });
        if has_app {
            return DiscordInfo {
                dir: Some(dir),
                update_exe: Some(update_exe),
                exe_name: Some(exe_name),
            };
        }
    }
    DiscordInfo::default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::fixtures;
    use crate::model::Status;
    use crate::platform::fake::{FakePlatform, LOCAL};

    #[test]
    fn detects_stable_discord() {
        let info = detect(&fixtures::with_discord(FakePlatform::new()));
        assert_eq!(info.update_exe, Some(fixtures::discord_update_exe()));
        assert_eq!(info.exe_name.as_deref(), Some("Discord.exe"));
        assert_eq!(info.state().status, Status::Ready);
    }

    #[test]
    fn detects_canary_when_stable_is_absent() {
        let platform = FakePlatform::new()
            .file(&format!("{LOCAL}\\DiscordCanary\\Update.exe"))
            .file(&format!(
                "{LOCAL}\\DiscordCanary\\app-1.0.700\\DiscordCanary.exe"
            ));
        let info = detect(&platform);
        assert_eq!(info.exe_name.as_deref(), Some("DiscordCanary.exe"));
    }

    #[test]
    fn half_finished_installation_is_missing() {
        let platform = FakePlatform::new().file(&fixtures::discord_update_exe());
        let state = detect(&platform).state();
        assert_eq!(state.status, Status::Missing);
        assert_eq!(state.actions, vec![Action::Install]);
    }

    use crate::detect::fixtures::discord_ready as ready_frame;

    #[test]
    fn builds_the_handshake_frame_for_the_application() {
        let frame = handshake_frame("1234567890");
        assert_eq!(frame[..4], [0, 0, 0, 0]);
        let length = u32::from_le_bytes([frame[4], frame[5], frame[6], frame[7]]) as usize;
        assert_eq!(length, frame.len() - 8);
        assert_eq!(
            std::str::from_utf8(&frame[8..]).unwrap(),
            "{\"client_id\":\"1234567890\",\"v\":1}"
        );
    }

    #[test]
    fn reads_the_signed_in_account_from_the_ready_message() {
        let frame =
            ready_frame("{\"id\":\"42\",\"username\":\"example\",\"global_name\":\"Example\"}");
        assert_eq!(
            parse_reply(&frame),
            DiscordAccount::SignedIn {
                name: "Example".to_string()
            }
        );
        let plain = ready_frame("{\"id\":\"42\",\"username\":\"example\",\"global_name\":null}");
        assert_eq!(
            parse_reply(&plain),
            DiscordAccount::SignedIn {
                name: "example".to_string()
            }
        );
    }

    #[test]
    fn treats_a_ready_message_without_account_as_signed_out() {
        assert_eq!(
            parse_reply(&ready_frame("{\"id\":\"0\"}")),
            DiscordAccount::SignedOut
        );
        assert_eq!(parse_reply(&ready_frame("null")), DiscordAccount::SignedOut);
    }

    #[test]
    fn leaves_everything_else_undecided() {
        let mut closed = 2u32.to_le_bytes().to_vec();
        let payload = b"{\"code\":4000,\"message\":\"Invalid Client ID\"}";
        closed.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        closed.extend_from_slice(payload);
        assert_eq!(parse_reply(&closed), DiscordAccount::Unknown);
        assert_eq!(parse_reply(&[1, 0, 0]), DiscordAccount::Unknown);
        assert_eq!(
            parse_reply(&[1, 0, 0, 0, 2, 0, 0, 0, b'{', b'x']),
            DiscordAccount::Unknown
        );
    }

    #[test]
    fn asks_the_first_discord_that_answers_like_fivem_does() {
        let user = "{\"id\":\"42\",\"username\":\"example\"}";
        let platform = FakePlatform::new()
            .pipe_reply("discord-ipc-1", ready_frame("{\"id\":\"0\"}"))
            .pipe_reply("discord-ipc-2", ready_frame(user));
        assert_eq!(account(&platform, "1"), DiscordAccount::SignedOut);
        assert_eq!(
            account(&FakePlatform::new().pipe("discord-ipc-0"), "1"),
            DiscordAccount::Unknown
        );
        assert_eq!(account(&FakePlatform::new(), "1"), DiscordAccount::Unknown);
    }

    #[test]
    fn running_state_follows_ipc_pipe() {
        assert!(!is_running(&FakePlatform::new()));
        assert!(is_running(&FakePlatform::new().pipe("discord-ipc-3")));
    }
}
