use crate::model::{Action, ComponentId, ComponentState, Reason};
use crate::platform::{registry_any, Hive, KnownDir, Platform};
use crate::winpath;

const SCHEME_KEY: &str = "Software\\Classes\\fivem";
const SCHEME_MARKER: &str = "URL Protocol";
const HANDLER_KEYS: [&str; 2] = [
    "Software\\Classes\\FiveM.ProtocolHandler\\shell\\open\\command",
    "Software\\Classes\\fivem\\shell\\open\\command",
];
const HIVES: [Hive; 2] = [Hive::CurrentUser, Hive::LocalMachine];
pub const EXE: &str = "FiveM.exe";
const APP_DIR: &str = "FiveM.app";

#[derive(Debug, Clone, Default)]
pub struct FivemInfo {
    pub exe: Option<String>,
    pub installed: bool,
    pub protocol_registered: bool,
    pub running: bool,
}

impl FivemInfo {
    pub fn dir(&self) -> Option<&str> {
        self.exe.as_deref().and_then(winpath::parent)
    }

    pub fn state(&self) -> ComponentState {
        match &self.exe {
            Some(exe) if self.installed && self.protocol_registered => {
                ComponentState::ready(ComponentId::Fivem, exe.clone())
            }
            _ if self.running => ComponentState::action_required(
                ComponentId::Fivem,
                Reason::SetupRunning,
                Vec::new(),
            ),
            Some(_) => ComponentState::action_required(
                ComponentId::Fivem,
                Reason::NeedsFirstRun,
                vec![Action::FirstRun],
            ),
            None => ComponentState::missing(ComponentId::Fivem, vec![Action::Install]),
        }
    }
}

fn launcher_exe(command_exe: &str) -> String {
    let lower = command_exe.to_ascii_lowercase();
    match lower.find("\\fivem.app\\") {
        Some(index) => winpath::join(&command_exe[..index], EXE),
        None => command_exe.to_string(),
    }
}

fn is_installed(platform: &dyn Platform, exe: &str) -> bool {
    winpath::parent(exe).is_some_and(|dir| platform.dir_exists(&winpath::join(dir, APP_DIR)))
}

fn handler_exe(platform: &dyn Platform) -> Option<String> {
    HANDLER_KEYS
        .iter()
        .find_map(|key| registry_any(platform, &HIVES, key, ""))
        .and_then(|command| winpath::executable_from_command(&command))
        .map(|exe| winpath::normalize(&exe))
}

fn scheme_registered(platform: &dyn Platform) -> bool {
    HIVES.iter().any(|hive| {
        platform
            .registry_string(*hive, SCHEME_KEY, SCHEME_MARKER)
            .is_some()
    })
}

pub fn detect(platform: &dyn Platform) -> FivemInfo {
    let handler = handler_exe(platform).filter(|exe| platform.file_exists(exe));
    let protocol_registered = handler.is_some() && scheme_registered(platform);
    let default = platform
        .known_dir(KnownDir::LocalAppData)
        .map(|dir| winpath::join(&dir, &format!("FiveM\\{EXE}")));

    let candidates: Vec<String> = [handler.as_deref().map(launcher_exe), default]
        .into_iter()
        .flatten()
        .filter(|exe| platform.file_exists(exe))
        .collect();
    let installed = candidates
        .iter()
        .find(|exe| is_installed(platform, exe))
        .cloned();

    FivemInfo {
        installed: installed.is_some(),
        exe: installed.or_else(|| candidates.into_iter().next()),
        protocol_registered,
        running: platform.process_running(EXE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::fixtures;
    use crate::model::Status;
    use crate::platform::fake::{FakePlatform, LOCAL};

    #[test]
    fn detects_default_installation_with_link_handler() {
        let platform = fixtures::with_fivem(FakePlatform::new());
        let info = detect(&platform);
        assert_eq!(info.exe, Some(fixtures::fivem_exe()));
        assert!(info.installed);
        assert!(info.protocol_registered);
        assert_eq!(info.dir(), Some(format!("{LOCAL}\\FiveM").as_str()));
        assert_eq!(info.state().status, Status::Ready);
    }

    #[test]
    fn downloaded_but_never_started_needs_first_run() {
        let platform = FakePlatform::new().file(&fixtures::fivem_exe());
        let info = detect(&platform);
        assert!(!info.installed);
        assert!(!info.protocol_registered);
        let state = info.state();
        assert_eq!(state.status, Status::ActionRequired);
        assert_eq!(state.reason, Some(Reason::NeedsFirstRun));
        assert_eq!(state.actions, vec![Action::FirstRun]);
    }

    #[test]
    fn running_setup_is_shown_instead_of_offering_another_start() {
        let fresh = FakePlatform::new().process("FiveM.exe");
        let state = detect(&fresh).state();
        assert_eq!(state.reason, Some(Reason::SetupRunning));
        assert!(state.actions.is_empty());

        let copied = FakePlatform::new()
            .file(&fixtures::fivem_exe())
            .process("fivem.exe");
        assert_eq!(detect(&copied).state().reason, Some(Reason::SetupRunning));

        let ready = fixtures::with_fivem(FakePlatform::new()).process("FiveM.exe");
        assert_eq!(detect(&ready).state().status, Status::Ready);
    }

    #[test]
    fn installed_without_link_handler_needs_first_run() {
        let platform = FakePlatform::new()
            .file(&fixtures::fivem_exe())
            .file(&format!("{LOCAL}\\FiveM\\FiveM.app\\CitizenGame.dll"));
        let info = detect(&platform);
        assert!(info.installed);
        assert!(!info.protocol_registered);
        assert_eq!(info.state().reason, Some(Reason::NeedsFirstRun));
    }

    #[test]
    fn accepts_legacy_handler_below_the_scheme_key() {
        let exe = fixtures::fivem_exe();
        let platform = FakePlatform::new()
            .file(&exe)
            .file(&format!("{LOCAL}\\FiveM\\FiveM.app\\CitizenGame.dll"))
            .registry(Hive::CurrentUser, SCHEME_KEY, SCHEME_MARKER, "")
            .registry(
                Hive::CurrentUser,
                HANDLER_KEYS[1],
                "",
                &format!("\"{exe}\" \"%1\""),
            );
        let info = detect(&platform);
        assert!(info.protocol_registered);
        assert_eq!(info.state().status, Status::Ready);
    }

    #[test]
    fn resolves_custom_location_from_subprocess_handler_command() {
        let platform = FakePlatform::new()
            .registry(Hive::CurrentUser, SCHEME_KEY, SCHEME_MARKER, "")
            .registry(
                Hive::CurrentUser,
                HANDLER_KEYS[0],
                "",
                "\"D:\\Spiele\\FiveM\\FiveM.app\\data\\cache\\subprocess\\FiveM_GTAProcess.exe\" \"%1\"",
            )
            .file("D:\\Spiele\\FiveM\\FiveM.exe")
            .file("D:\\Spiele\\FiveM\\FiveM.app\\data\\cache\\subprocess\\FiveM_GTAProcess.exe");
        let info = detect(&platform);
        assert_eq!(info.exe.as_deref(), Some("D:\\Spiele\\FiveM\\FiveM.exe"));
        assert!(info.installed);
        assert!(info.protocol_registered);
    }

    #[test]
    fn stale_handler_entry_is_not_trusted() {
        let platform = FakePlatform::new()
            .registry(Hive::CurrentUser, SCHEME_KEY, SCHEME_MARKER, "")
            .registry(
                Hive::CurrentUser,
                HANDLER_KEYS[0],
                "",
                "\"C:\\Gone\\FiveM.exe\" \"%1\"",
            );
        let info = detect(&platform);
        assert_eq!(info.exe, None);
        assert!(!info.protocol_registered);
        assert_eq!(info.state().status, Status::Missing);
    }

    #[test]
    fn handler_without_scheme_marker_is_not_a_registered_link() {
        let exe = fixtures::fivem_exe();
        let platform = FakePlatform::new()
            .file(&exe)
            .file(&format!("{LOCAL}\\FiveM\\FiveM.app\\CitizenGame.dll"))
            .registry(
                Hive::CurrentUser,
                HANDLER_KEYS[0],
                "",
                &format!("\"{exe}\" \"%1\""),
            );
        assert!(!detect(&platform).protocol_registered);
    }
}
