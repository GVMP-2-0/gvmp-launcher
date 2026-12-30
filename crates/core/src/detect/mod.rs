pub mod discord;
pub mod fivem;
pub mod gta;
pub mod teamspeak;
pub mod voice_plugin;

use crate::config::Config;
use crate::model::{ComponentId, ComponentState, LauncherState, Settings};
use crate::platform::Platform;

pub struct Context<'a> {
    pub platform: &'a dyn Platform,
    pub config: &'a Config,
    pub settings: &'a Settings,
}

#[derive(Debug, Clone, Default)]
pub struct Detection {
    pub gta: gta::GtaInfo,
    pub fivem: fivem::FivemInfo,
    pub teamspeak: teamspeak::TeamspeakInfo,
    pub voice: voice_plugin::VoiceInfo,
    pub discord: discord::DiscordInfo,
}

impl Detection {
    pub fn states(&self) -> Vec<ComponentState> {
        vec![
            self.gta.state(),
            self.fivem.state(),
            self.teamspeak.state(),
            self.voice.state(),
            self.discord.state(),
        ]
    }

    pub fn launcher_state(&self) -> LauncherState {
        let components = self.states();
        let can_play = components.iter().all(ComponentState::is_ready);
        LauncherState {
            components,
            can_play,
        }
    }

    pub fn not_ready(&self) -> Vec<ComponentId> {
        self.states()
            .into_iter()
            .filter(|state| !state.is_ready())
            .map(|state| state.id)
            .collect()
    }
}

pub fn detect(ctx: &Context<'_>) -> Detection {
    let fivem = fivem::detect(ctx.platform);
    let gta = gta::detect(ctx, fivem.dir());
    let teamspeak = teamspeak::detect(ctx.platform);
    let voice = voice_plugin::detect(ctx.platform, ctx.config, &teamspeak);
    let discord = discord::detect(ctx.platform);
    Detection {
        gta,
        fivem,
        teamspeak,
        voice,
        discord,
    }
}

#[cfg(test)]
pub(crate) mod fixtures {
    use crate::platform::fake::{FakePlatform, LOCAL, PROGRAM_FILES, PROGRAM_FILES_X86, ROAMING};
    use crate::platform::Hive;

    pub const GTA_DIR: &str = "Q:\\SteamLibrary\\steamapps\\common\\Grand Theft Auto V";
    pub const TS_DIR: &str = "C:\\Program Files\\TeamSpeak 3 Client";

    pub fn fivem_exe() -> String {
        format!("{LOCAL}\\FiveM\\FiveM.exe")
    }

    pub fn discord_update_exe() -> String {
        format!("{LOCAL}\\Discord\\Update.exe")
    }

    pub fn voice_dll() -> String {
        format!("{ROAMING}\\TS3Client\\plugins\\GVMP-Voice_win64.dll")
    }

    pub fn with_steam_gta(platform: FakePlatform) -> FakePlatform {
        let steam = format!("{PROGRAM_FILES_X86}\\Steam");
        platform
            .registry(
                Hive::LocalMachine,
                "SOFTWARE\\WOW6432Node\\Valve\\Steam",
                "InstallPath",
                &steam,
            )
            .file(&format!("{steam}\\steam.exe"))
            .file_with(
                &format!("{steam}\\steamapps\\libraryfolders.vdf"),
                "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"Q:\\\\SteamLibrary\"\n\t}\n}\n",
            )
            .file_with(
                "Q:\\SteamLibrary\\steamapps\\appmanifest_271590.acf",
                "\"AppState\"\n{\n\t\"appid\"\t\t\"271590\"\n\t\"installdir\"\t\t\"Grand Theft Auto V\"\n}\n",
            )
            .file(&format!("{GTA_DIR}\\GTA5.exe"))
    }

    pub fn with_fivem(platform: FakePlatform) -> FakePlatform {
        let exe = fivem_exe();
        platform
            .file(&exe)
            .file(&format!("{LOCAL}\\FiveM\\FiveM.app\\CitizenGame.dll"))
            .registry(
                Hive::CurrentUser,
                "Software\\Classes\\fivem",
                "URL Protocol",
                "",
            )
            .registry(
                Hive::CurrentUser,
                "Software\\Classes\\FiveM.ProtocolHandler\\shell\\open\\command",
                "",
                &format!("\"{exe}\" \"%1\""),
            )
    }

    pub fn with_teamspeak(platform: FakePlatform) -> FakePlatform {
        platform
            .registry(
                Hive::LocalMachine,
                "SOFTWARE\\TeamSpeak 3 Client",
                "",
                TS_DIR,
            )
            .file(&format!(
                "{PROGRAM_FILES}\\TeamSpeak 3 Client\\ts3client_win64.exe"
            ))
            .file(&format!(
                "{PROGRAM_FILES}\\TeamSpeak 3 Client\\package_inst.exe"
            ))
    }

    pub fn with_voice_plugin(platform: FakePlatform) -> FakePlatform {
        platform.file(&voice_dll())
    }

    pub fn with_discord(platform: FakePlatform) -> FakePlatform {
        platform
            .file(&discord_update_exe())
            .file(&format!("{LOCAL}\\Discord\\app-1.0.9270\\Discord.exe"))
    }

    pub const TEAMSPEAK_ID: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAA=";
    pub const TEAMSPEAK_ID_PATH: &str = "/teamspeak-id";
    pub const TEAMSPEAK_ELSEWHERE: &str = "{\"connected\":false,\"uid\":\"\"}";

    pub fn teamspeak_connected() -> String {
        format!("{{\"connected\":true,\"uid\":\"{TEAMSPEAK_ID}\"}}")
    }

    pub fn discord_ready(user: &str) -> Vec<u8> {
        let payload = format!(
            "{{\"cmd\":\"DISPATCH\",\"evt\":\"READY\",\"data\":{{\"v\":1,\"user\":{user}}},\"nonce\":null}}"
        );
        let mut frame = 1u32.to_le_bytes().to_vec();
        frame.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        frame.extend_from_slice(payload.as_bytes());
        frame
    }

    pub fn complete() -> FakePlatform {
        with_discord(with_voice_plugin(with_teamspeak(with_fivem(
            with_steam_gta(FakePlatform::new()),
        ))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Action, Reason, Status};
    use crate::platform::fake::FakePlatform;

    fn run(platform: &FakePlatform) -> Detection {
        let config = Config::embedded();
        let settings = Settings::default();
        detect(&Context {
            platform,
            config: &config,
            settings: &settings,
        })
    }

    #[test]
    fn empty_machine_reports_everything_missing() {
        let detection = run(&FakePlatform::new());
        let state = detection.launcher_state();
        assert!(!state.can_play);
        let statuses: Vec<Status> = state.components.iter().map(|c| c.status).collect();
        assert_eq!(
            statuses,
            vec![
                Status::Missing,
                Status::Missing,
                Status::Missing,
                Status::Blocked,
                Status::Missing
            ]
        );
        assert_eq!(state.components[0].actions, vec![Action::PickFolder]);
        assert_eq!(state.components[3].reason, Some(Reason::NeedsTeamspeak));
        assert_eq!(detection.not_ready().len(), 5);
    }

    #[test]
    fn complete_machine_can_play() {
        let detection = run(&fixtures::complete());
        let state = detection.launcher_state();
        assert!(state.can_play, "{:?}", state.components);
        assert_eq!(
            state.components[0].detail.as_deref(),
            Some(fixtures::GTA_DIR)
        );
        assert!(detection.fivem.protocol_registered);
        assert!(detection.not_ready().is_empty());
    }
}
