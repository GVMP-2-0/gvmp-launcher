use crate::model::{Action, ComponentId, ComponentState, Reason};
use crate::platform::{registry_any, Hive, KnownDir, Platform};
use crate::winpath;

pub const CLIENT_EXE: &str = "ts3client_win64.exe";
const CLIENT_EXE_32: &str = "ts3client_win32.exe";
const INSTALL_DIR: &str = "TeamSpeak 3 Client";
const PROTOCOL_KEY: &str = "Software\\Classes\\ts3server\\shell\\open\\command";
const REGISTRY: [(Hive, &str); 3] = [
    (Hive::LocalMachine, "SOFTWARE\\TeamSpeak 3 Client"),
    (Hive::CurrentUser, "SOFTWARE\\TeamSpeak 3 Client"),
    (
        Hive::LocalMachine,
        "SOFTWARE\\WOW6432Node\\TeamSpeak 3 Client",
    ),
];
const DEFAULT_PARENTS: [KnownDir; 3] = [
    KnownDir::ProgramFiles,
    KnownDir::LocalAppData,
    KnownDir::ProgramFilesX86,
];

#[derive(Debug, Clone, Default)]
pub struct TeamspeakInfo {
    pub dir: Option<String>,
    pub only_32bit: bool,
}

impl TeamspeakInfo {
    pub fn state(&self) -> ComponentState {
        match &self.dir {
            Some(dir) => ComponentState::ready(ComponentId::Teamspeak, dir.clone()),
            None if self.only_32bit => ComponentState::action_required(
                ComponentId::Teamspeak,
                Reason::Needs64Bit,
                vec![Action::Install],
            ),
            None => ComponentState::missing(ComponentId::Teamspeak, vec![Action::Install]),
        }
    }
}

fn candidates(platform: &dyn Platform) -> Vec<String> {
    let mut dirs: Vec<String> = Vec::new();
    let mut push = |dir: String| {
        let dir = winpath::normalize(&dir);
        if !dir.is_empty()
            && !dirs
                .iter()
                .any(|existing| existing.eq_ignore_ascii_case(&dir))
        {
            dirs.push(dir);
        }
    };
    for (hive, key) in REGISTRY {
        if let Some(dir) = platform.registry_string(hive, key, "") {
            push(dir);
        }
    }
    let from_protocol = registry_any(
        platform,
        &[Hive::CurrentUser, Hive::LocalMachine],
        PROTOCOL_KEY,
        "",
    )
    .and_then(|command| winpath::executable_from_command(&command));
    if let Some(dir) = from_protocol.as_deref().and_then(winpath::parent) {
        push(dir.to_string());
    }
    for parent in DEFAULT_PARENTS {
        if let Some(parent) = platform.known_dir(parent) {
            push(winpath::join(&parent, INSTALL_DIR));
        }
    }
    dirs
}

pub fn detect(platform: &dyn Platform) -> TeamspeakInfo {
    let dirs = candidates(platform);
    let dir = dirs
        .iter()
        .find(|dir| platform.file_exists(&winpath::join(dir, CLIENT_EXE)))
        .cloned();
    let only_32bit = dir.is_none()
        && dirs
            .iter()
            .any(|dir| platform.file_exists(&winpath::join(dir, CLIENT_EXE_32)));
    TeamspeakInfo { dir, only_32bit }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::fixtures;
    use crate::model::Status;
    use crate::platform::fake::{FakePlatform, LOCAL, PROGRAM_FILES_X86};

    #[test]
    fn detects_registry_installation() {
        let platform = fixtures::with_teamspeak(FakePlatform::new());
        let info = detect(&platform);
        assert_eq!(info.dir.as_deref(), Some(fixtures::TS_DIR));
        assert_eq!(info.state().status, Status::Ready);
    }

    #[test]
    fn detects_per_user_installation_without_registry() {
        let dir = format!("{LOCAL}\\TeamSpeak 3 Client");
        let platform = FakePlatform::new().file(&format!("{dir}\\ts3client_win64.exe"));
        assert_eq!(detect(&platform).dir, Some(dir));
    }

    #[test]
    fn detects_custom_location_from_protocol_handler() {
        let platform = FakePlatform::new()
            .registry(
                Hive::CurrentUser,
                PROTOCOL_KEY,
                "",
                "\"D:\\Tools\\TS3\\ts3client_win64.exe\" \"%1\"",
            )
            .file("D:\\Tools\\TS3\\ts3client_win64.exe");
        assert_eq!(detect(&platform).dir.as_deref(), Some("D:\\Tools\\TS3"));
    }

    #[test]
    fn flags_32_bit_only_client() {
        let platform = FakePlatform::new().file(&format!(
            "{PROGRAM_FILES_X86}\\TeamSpeak 3 Client\\ts3client_win32.exe"
        ));
        let info = detect(&platform);
        assert_eq!(info.dir, None);
        assert!(info.only_32bit);
        let state = info.state();
        assert_eq!(state.reason, Some(Reason::Needs64Bit));
        assert_eq!(state.actions, vec![Action::Install]);
    }
}
