use super::Context;
use crate::model::{Action, ComponentId, ComponentState, Reason};
use crate::platform::{Hive, KnownDir, Platform};
use crate::{vdf, winpath};

pub const LEGACY_EXE: &str = "GTA5.exe";
pub const ENHANCED_EXE: &str = "GTA5_Enhanced.exe";

const ROCKSTAR_KEY: &str = "SOFTWARE\\WOW6432Node\\Rockstar Games";
const LEGACY_REGISTRY: [(&str, &str, Option<&str>); 4] = [
    ("Grand Theft Auto V", "InstallFolder", None),
    ("GTAV", "InstallFolder", None),
    ("GTAV", "InstallFolderSteam", Some("\\GTAV")),
    ("GTAV", "InstallFolderEpic", None),
];
const ENHANCED_REGISTRY: [&str; 2] = ["GTAV Enhanced", "Grand Theft Auto V Enhanced"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Store {
    Steam,
    Epic,
    Rockstar,
}

impl Store {
    pub fn action(self) -> Action {
        match self {
            Store::Steam => Action::OpenSteam,
            Store::Epic => Action::OpenEpic,
            Store::Rockstar => Action::OpenRockstar,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FolderError {
    EnhancedOnly,
    NotGta,
}

#[derive(Debug, Clone, Default)]
pub struct GtaInfo {
    pub path: Option<String>,
    pub enhanced_only: bool,
    pub stores: Vec<Store>,
    pub rockstar_launcher: Option<String>,
}

impl GtaInfo {
    pub fn state(&self) -> ComponentState {
        if let Some(path) = &self.path {
            return ComponentState::ready(ComponentId::Gta, path.clone());
        }
        let mut actions: Vec<Action> = self.stores.iter().map(|store| store.action()).collect();
        actions.push(Action::PickFolder);
        if self.enhanced_only {
            ComponentState::action_required(ComponentId::Gta, Reason::EnhancedOnly, actions)
        } else {
            ComponentState::missing(ComponentId::Gta, actions)
        }
    }
}

pub fn is_legacy_dir(platform: &dyn Platform, dir: &str) -> bool {
    platform.file_exists(&winpath::join(dir, LEGACY_EXE))
}

pub fn is_enhanced_dir(platform: &dyn Platform, dir: &str) -> bool {
    platform.file_exists(&winpath::join(dir, ENHANCED_EXE))
}

pub fn validate_folder(platform: &dyn Platform, dir: &str) -> Result<String, FolderError> {
    let dir = winpath::normalize(dir);
    if is_legacy_dir(platform, &dir) {
        Ok(dir)
    } else if is_enhanced_dir(platform, &dir) {
        Err(FolderError::EnhancedOnly)
    } else {
        Err(FolderError::NotGta)
    }
}

pub fn ini_value(text: &str, section: &str, key: &str) -> Option<String> {
    let mut in_section = false;
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line = line.trim();
        if let Some(name) = line
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'))
        {
            in_section = name.trim().eq_ignore_ascii_case(section);
            continue;
        }
        if !in_section {
            continue;
        }
        if let Some((name, value)) = line.split_once('=') {
            if name.trim().eq_ignore_ascii_case(key) {
                let value = value.trim();
                return (!value.is_empty()).then(|| value.to_string());
            }
        }
    }
    None
}

fn steam_root(platform: &dyn Platform) -> Option<String> {
    [
        platform.registry_string(
            Hive::LocalMachine,
            "SOFTWARE\\WOW6432Node\\Valve\\Steam",
            "InstallPath",
        ),
        platform.registry_string(Hive::CurrentUser, "Software\\Valve\\Steam", "SteamPath"),
        platform
            .known_dir(KnownDir::ProgramFilesX86)
            .map(|dir| winpath::join(&dir, "Steam")),
    ]
    .into_iter()
    .flatten()
    .map(|path| winpath::normalize(&path))
    .find(|path| platform.file_exists(&winpath::join(path, "steam.exe")))
}

fn steam_libraries(platform: &dyn Platform, root: &str) -> Vec<String> {
    let mut libraries = vec![root.to_string()];
    let listing = platform
        .read_text(&winpath::join(root, "steamapps\\libraryfolders.vdf"))
        .and_then(|text| vdf::parse(&text));
    let Some(listing) = listing else {
        return libraries;
    };
    let Some(folders) = listing.get("libraryfolders") else {
        return libraries;
    };
    for (name, node) in folders.entries() {
        let path = match node {
            vdf::Node::Object(_) => node.get("path").and_then(vdf::Node::as_str),
            vdf::Node::Value(value) if name.bytes().all(|b| b.is_ascii_digit()) => {
                Some(value.as_str())
            }
            vdf::Node::Value(_) => None,
        };
        if let Some(path) = path {
            push_unique(&mut libraries, winpath::normalize(path));
        }
    }
    libraries
}

fn steam_app_dir(platform: &dyn Platform, library: &str, app_id: &str) -> Option<String> {
    let manifest = platform.read_text(&winpath::join(
        library,
        &format!("steamapps\\appmanifest_{app_id}.acf"),
    ))?;
    let node = vdf::parse(&manifest)?;
    let install_dir = node.get("AppState")?.get("installdir")?.as_str()?;
    if install_dir.is_empty() || install_dir.contains("..") {
        return None;
    }
    Some(winpath::join(
        library,
        &format!("steamapps\\common\\{install_dir}"),
    ))
}

fn epic_manifest_dir(platform: &dyn Platform) -> Option<String> {
    platform
        .known_dir(KnownDir::ProgramData)
        .map(|dir| winpath::join(&dir, "Epic\\EpicGamesLauncher\\Data\\Manifests"))
}

fn epic_dirs(platform: &dyn Platform) -> Vec<String> {
    let Some(manifests) = epic_manifest_dir(platform) else {
        return Vec::new();
    };
    platform
        .list_dir(&manifests)
        .into_iter()
        .filter(|name| name.to_ascii_lowercase().ends_with(".item"))
        .filter_map(|name| platform.read_text(&winpath::join(&manifests, &name)))
        .filter_map(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .filter(|item| {
            let field = |name: &str| item[name].as_str().unwrap_or_default().to_ascii_lowercase();
            field("DisplayName").contains("grand theft auto v")
                || field("LaunchExecutable").contains("gtav")
        })
        .filter_map(|item| item["InstallLocation"].as_str().map(winpath::normalize))
        .collect()
}

fn push_unique(list: &mut Vec<String>, value: String) {
    if !value.is_empty()
        && !list
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(&value))
    {
        list.push(value);
    }
}

fn stores(platform: &dyn Platform, steam: Option<&str>) -> (Vec<Store>, Option<String>) {
    let mut stores = Vec::new();
    if steam.is_some() {
        stores.push(Store::Steam);
    }
    let epic_registered = platform
        .registry_string(
            Hive::LocalMachine,
            "SOFTWARE\\WOW6432Node\\Epic Games\\EpicGamesLauncher",
            "AppDataPath",
        )
        .is_some();
    let epic_manifests = epic_manifest_dir(platform).is_some_and(|dir| platform.dir_exists(&dir));
    if epic_registered || epic_manifests {
        stores.push(Store::Epic);
    }
    let rockstar = platform
        .registry_string(
            Hive::LocalMachine,
            &format!("{ROCKSTAR_KEY}\\Launcher"),
            "InstallFolder",
        )
        .map(|dir| winpath::join(&winpath::normalize(&dir), "Launcher.exe"))
        .filter(|exe| platform.file_exists(exe));
    if rockstar.is_some() {
        stores.push(Store::Rockstar);
    }
    (stores, rockstar)
}

pub fn detect(ctx: &Context<'_>, fivem_dir: Option<&str>) -> GtaInfo {
    let platform = ctx.platform;
    let mut legacy: Vec<String> = Vec::new();
    let mut enhanced: Vec<String> = Vec::new();

    if let Some(path) = &ctx.settings.gta_path {
        push_unique(&mut legacy, winpath::normalize(path));
    }
    if let Some(dir) = fivem_dir {
        let ini = platform.read_text(&winpath::join(dir, "FiveM.app\\CitizenFX.ini"));
        if let Some(path) = ini.and_then(|text| ini_value(&text, "Game", "IVPath")) {
            push_unique(&mut legacy, winpath::normalize(&path));
        }
    }

    let steam = steam_root(platform);
    if let Some(root) = &steam {
        for library in steam_libraries(platform, root) {
            if let Some(dir) = steam_app_dir(platform, &library, &ctx.config.gta.steam_app_id) {
                push_unique(&mut legacy, dir);
            }
            if let Some(dir) =
                steam_app_dir(platform, &library, &ctx.config.gta.steam_enhanced_app_id)
            {
                push_unique(&mut enhanced, dir);
            }
        }
    }

    for (key, value, suffix) in LEGACY_REGISTRY {
        let found =
            platform.registry_string(Hive::LocalMachine, &format!("{ROCKSTAR_KEY}\\{key}"), value);
        if let Some(path) = found {
            let path = winpath::normalize(&path);
            let path =
                match suffix.and_then(|suffix| winpath::strip_suffix_ignore_case(&path, suffix)) {
                    Some(stripped) => stripped.to_string(),
                    None => path,
                };
            push_unique(&mut legacy, path);
        }
    }
    for key in ENHANCED_REGISTRY {
        let found = platform.registry_string(
            Hive::LocalMachine,
            &format!("{ROCKSTAR_KEY}\\{key}"),
            "InstallFolder",
        );
        if let Some(path) = found {
            push_unique(&mut enhanced, winpath::normalize(&path));
        }
    }
    for dir in epic_dirs(platform) {
        push_unique(&mut legacy, dir);
    }

    let path = legacy
        .iter()
        .find(|dir| is_legacy_dir(platform, dir))
        .cloned();
    let enhanced_only = path.is_none()
        && legacy
            .iter()
            .chain(enhanced.iter())
            .any(|dir| is_enhanced_dir(platform, dir));
    let (stores, rockstar_launcher) = stores(platform, steam.as_deref());

    GtaInfo {
        path,
        enhanced_only,
        stores,
        rockstar_launcher,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::detect::fixtures;
    use crate::model::{Settings, Status};
    use crate::platform::fake::{FakePlatform, LOCAL, PROGRAM_DATA, PROGRAM_FILES_X86};

    fn run(platform: &FakePlatform, settings: &Settings, fivem_dir: Option<&str>) -> GtaInfo {
        let config = Config::embedded();
        detect(
            &Context {
                platform,
                config: &config,
                settings,
            },
            fivem_dir,
        )
    }

    #[test]
    fn reads_ini_value_from_matching_section() {
        let text = "\u{feff}[Other]\nIVPath=X:\\Wrong\n[Game]\r\nIVPath=Q:\\SteamLibrary\\steamapps\\common\\Grand Theft Auto V\r\nSavedBuildNumber=3751\r\n";
        assert_eq!(
            ini_value(text, "game", "ivpath").as_deref(),
            Some("Q:\\SteamLibrary\\steamapps\\common\\Grand Theft Auto V")
        );
        assert_eq!(ini_value(text, "Game", "Missing"), None);
    }

    #[test]
    fn finds_gta_through_steam_library() {
        let platform = fixtures::with_steam_gta(FakePlatform::new());
        let info = run(&platform, &Settings::default(), None);
        assert_eq!(info.path.as_deref(), Some(fixtures::GTA_DIR));
        assert_eq!(info.stores, vec![Store::Steam]);
        assert!(!info.enhanced_only);
    }

    #[test]
    fn finds_gta_through_fivem_ini() {
        let fivem_dir = format!("{LOCAL}\\FiveM");
        let platform = FakePlatform::new()
            .file_with(
                &format!("{fivem_dir}\\FiveM.app\\CitizenFX.ini"),
                "[Game]\nIVPath=D:\\Games\\GTAV\n",
            )
            .file("D:\\Games\\GTAV\\GTA5.exe");
        let info = run(&platform, &Settings::default(), Some(&fivem_dir));
        assert_eq!(info.path.as_deref(), Some("D:\\Games\\GTAV"));
    }

    #[test]
    fn prefers_manually_chosen_folder_and_falls_back_when_it_vanishes() {
        let platform = fixtures::with_steam_gta(FakePlatform::new()).file("E:\\GTA\\GTA5.exe");
        let chosen = Settings {
            gta_path: Some("E:/GTA/".to_string()),
            ..Settings::default()
        };
        assert_eq!(
            run(&platform, &chosen, None).path.as_deref(),
            Some("E:\\GTA")
        );
        let stale = Settings {
            gta_path: Some("Z:\\Gone".to_string()),
            ..Settings::default()
        };
        assert_eq!(
            run(&platform, &stale, None).path.as_deref(),
            Some(fixtures::GTA_DIR)
        );
    }

    #[test]
    fn strips_gtav_suffix_from_rockstar_registry_value() {
        let platform = FakePlatform::new()
            .registry(
                Hive::LocalMachine,
                "SOFTWARE\\WOW6432Node\\Rockstar Games\\GTAV",
                "InstallFolderSteam",
                "D:\\Steam\\steamapps\\common\\Grand Theft Auto V\\GTAV",
            )
            .file("D:\\Steam\\steamapps\\common\\Grand Theft Auto V\\GTA5.exe");
        let info = run(&platform, &Settings::default(), None);
        assert_eq!(
            info.path.as_deref(),
            Some("D:\\Steam\\steamapps\\common\\Grand Theft Auto V")
        );
    }

    #[test]
    fn finds_gta_through_epic_manifest() {
        let manifests = format!("{PROGRAM_DATA}\\Epic\\EpicGamesLauncher\\Data\\Manifests");
        let platform = FakePlatform::new()
            .file_with(
                &format!("{manifests}\\A1.item"),
                r#"{"DisplayName":"Fortnite","InstallLocation":"E:\\Epic\\Fortnite","LaunchExecutable":"FortniteLauncher.exe"}"#,
            )
            .file_with(
                &format!("{manifests}\\B2.item"),
                r#"{"DisplayName":"Grand Theft Auto V","InstallLocation":"E:\\Epic\\GTAV","LaunchExecutable":"PlayGTAV.exe"}"#,
            )
            .file("E:\\Epic\\GTAV\\GTA5.exe");
        let info = run(&platform, &Settings::default(), None);
        assert_eq!(info.path.as_deref(), Some("E:\\Epic\\GTAV"));
        assert_eq!(info.stores, vec![Store::Epic]);
    }

    #[test]
    fn reports_enhanced_only_installation() {
        let steam = format!("{PROGRAM_FILES_X86}\\Steam");
        let enhanced_dir = format!("{steam}\\steamapps\\common\\Grand Theft Auto V Enhanced");
        let platform = FakePlatform::new()
            .file(&format!("{steam}\\steam.exe"))
            .file_with(
                &format!("{steam}\\steamapps\\appmanifest_3240220.acf"),
                "\"AppState\"\n{\n\t\"installdir\"\t\t\"Grand Theft Auto V Enhanced\"\n}\n",
            )
            .file(&format!("{enhanced_dir}\\GTA5_Enhanced.exe"));
        let info = run(&platform, &Settings::default(), None);
        assert_eq!(info.path, None);
        assert!(info.enhanced_only);
        let state = info.state();
        assert_eq!(state.status, Status::ActionRequired);
        assert_eq!(state.reason, Some(Reason::EnhancedOnly));
        assert_eq!(state.actions, vec![Action::OpenSteam, Action::PickFolder]);
    }

    #[test]
    fn validates_picked_folder() {
        let platform = FakePlatform::new()
            .file("D:\\Legacy\\GTA5.exe")
            .file("D:\\Enhanced\\GTA5_Enhanced.exe");
        assert_eq!(
            validate_folder(&platform, "D:/Legacy/"),
            Ok("D:\\Legacy".to_string())
        );
        assert_eq!(
            validate_folder(&platform, "D:\\Enhanced"),
            Err(FolderError::EnhancedOnly)
        );
        assert_eq!(
            validate_folder(&platform, "D:\\Other"),
            Err(FolderError::NotGta)
        );
    }

    #[test]
    fn lists_rockstar_launcher_when_registered() {
        let platform = FakePlatform::new()
            .registry(
                Hive::LocalMachine,
                "SOFTWARE\\WOW6432Node\\Rockstar Games\\Launcher",
                "InstallFolder",
                "C:\\Program Files\\Rockstar Games\\Launcher",
            )
            .file("C:\\Program Files\\Rockstar Games\\Launcher\\Launcher.exe");
        let info = run(&platform, &Settings::default(), None);
        assert_eq!(info.stores, vec![Store::Rockstar]);
        assert_eq!(
            info.rockstar_launcher.as_deref(),
            Some("C:\\Program Files\\Rockstar Games\\Launcher\\Launcher.exe")
        );
        assert_eq!(
            info.state().actions,
            vec![Action::OpenRockstar, Action::PickFolder]
        );
    }
}
