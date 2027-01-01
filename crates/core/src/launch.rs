use serde::{Deserialize, Serialize};

use crate::config::ClientSettings;
use crate::detect::discord::DiscordAccount;
use crate::detect::voice_plugin::{self, TeamspeakLink};
use crate::detect::{self, discord, teamspeak, Context, Detection};
use crate::model::{Action, ComponentId};
use crate::platform::{GameSettingsError, PlainRequest, Platform, PlatformError};
use crate::winpath;

const POLL_MS: u64 = 500;
const DISCORD_WAIT_MS: u64 = 30_000;
const DISCORD_LOGIN_WAIT_STARTED_MS: u64 = 12_000;
const DISCORD_LOGIN_WAIT_RUNNING_MS: u64 = 1_500;
const VOICE_WAIT_STARTED_MS: u64 = 20_000;
const VOICE_WAIT_RUNNING_MS: u64 = 2_000;
const TEAMSPEAK_SERVER_WAIT_MS: u64 = 20_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Attention {
    FivemRestartRequired,
    FivemSettingsFailed,
    DiscordNotRunning,
    DiscordSignedOut,
    VoiceInactive,
    TeamspeakNotConnected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayStep {
    Checking,
    Discord,
    Teamspeak,
    Voice,
    TeamspeakServer,
    Server,
    Game,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PlayOutcome {
    Started,
    NotReady { missing: Vec<ComponentId> },
    Attention { attention: Attention },
}

fn wait_until(platform: &dyn Platform, timeout_ms: u64, condition: impl Fn() -> bool) -> bool {
    let mut waited = 0;
    loop {
        if condition() {
            return true;
        }
        if waited >= timeout_ms {
            return false;
        }
        platform.sleep_ms(POLL_MS);
        waited += POLL_MS;
    }
}

pub fn play(
    ctx: &Context<'_>,
    ignore: &[Attention],
    on_step: &mut dyn FnMut(PlayStep),
) -> Result<PlayOutcome, PlatformError> {
    let platform = ctx.platform;
    on_step(PlayStep::Checking);
    let detection = detect::detect(ctx);
    let missing = detection.not_ready();
    if !missing.is_empty() {
        return Ok(PlayOutcome::NotReady { missing });
    }

    if !ignore.contains(&Attention::DiscordNotRunning) {
        on_step(PlayStep::Discord);
        let was_running = discord::is_running(platform);
        if !was_running {
            let started = match (&detection.discord.update_exe, &detection.discord.exe_name) {
                (Some(update_exe), Some(exe_name)) => platform
                    .start(
                        update_exe,
                        &["--processStart".to_string(), exe_name.clone()],
                    )
                    .is_ok(),
                _ => false,
            };
            if !started || !wait_until(platform, DISCORD_WAIT_MS, || discord::is_running(platform))
            {
                return Ok(PlayOutcome::Attention {
                    attention: Attention::DiscordNotRunning,
                });
            }
        }
        if let (Some(application), false) = (
            ctx.config.discord_application_id.as_deref(),
            ignore.contains(&Attention::DiscordSignedOut),
        ) {
            let signed_out =
                || discord::account(platform, application) == DiscordAccount::SignedOut;
            let patience = if was_running {
                DISCORD_LOGIN_WAIT_RUNNING_MS
            } else {
                DISCORD_LOGIN_WAIT_STARTED_MS
            };
            if signed_out() && !wait_until(platform, patience, || !signed_out()) {
                return Ok(PlayOutcome::Attention {
                    attention: Attention::DiscordSignedOut,
                });
            }
        }
    }

    if !ignore.contains(&Attention::VoiceInactive) {
        on_step(PlayStep::Teamspeak);
        let port = ctx.config.teamspeak.voice_port;
        let was_running = platform.process_running(teamspeak::CLIENT_EXE);
        let started = was_running || start_teamspeak(ctx, &detection);
        on_step(PlayStep::Voice);
        let timeout = if was_running {
            VOICE_WAIT_RUNNING_MS
        } else {
            VOICE_WAIT_STARTED_MS
        };
        if !started || !wait_until(platform, timeout, || platform.local_port_open(port)) {
            return Ok(PlayOutcome::Attention {
                attention: Attention::VoiceInactive,
            });
        }

        let link = || voice_plugin::teamspeak_link(platform, &ctx.config.teamspeak);
        if !ignore.contains(&Attention::TeamspeakNotConnected)
            && link() == TeamspeakLink::NotConnected
        {
            on_step(PlayStep::TeamspeakServer);
            if was_running {
                start_teamspeak(ctx, &detection);
            }
            let connected = || matches!(link(), TeamspeakLink::Connected { .. });
            if !wait_until(platform, TEAMSPEAK_SERVER_WAIT_MS, connected) {
                return Ok(PlayOutcome::Attention {
                    attention: Attention::TeamspeakNotConnected,
                });
            }
        }
    }

    let live = ctx
        .config
        .server
        .preconnect_endpoint
        .as_deref()
        .and_then(|endpoint| {
            on_step(PlayStep::Server);
            preconnect(platform, endpoint).settings
        });
    on_step(PlayStep::Game);
    let prepared = detection
        .fivem
        .dir()
        .ok_or(GameSettingsError::Unavailable)
        .and_then(|dir| prepare_game(ctx, dir, live));
    if let Err(error) = prepared {
        return Ok(PlayOutcome::Attention {
            attention: match error {
                GameSettingsError::Running => Attention::FivemRestartRequired,
                GameSettingsError::Unavailable => Attention::FivemSettingsFailed,
            },
        });
    }
    start_game(ctx)?;
    Ok(PlayOutcome::Started)
}

fn start_teamspeak(ctx: &Context<'_>, detection: &Detection) -> bool {
    let uri = &ctx.config.teamspeak.server_uri;
    if ctx.platform.open_uri(uri).is_ok() {
        return true;
    }
    match &detection.teamspeak.dir {
        Some(dir) => ctx
            .platform
            .start(
                &winpath::join(dir, teamspeak::CLIENT_EXE),
                std::slice::from_ref(uri),
            )
            .is_ok(),
        None => false,
    }
}

pub(crate) const CLIENT_AGENT: &str = "CitizenFX/1";
const ENDPOINTS_PROBE: &str = "method=getEndpoints&token=00000000-0000-0000-0000-000000000000";
const PRECONNECT_ROUNDS: u32 = 2;
const KNOWN_CONNECT_MS: u64 = 500;

pub fn preconnect(platform: &dyn Platform, endpoint: &str) -> Preparation {
    preconnect_while(platform, endpoint, &|| true)
}

#[derive(Debug, Default)]
pub struct Preparation {
    pub ready: bool,
    pub settings: Option<ClientSettings>,
}

pub(crate) fn preconnect_while(
    platform: &dyn Platform,
    endpoint: &str,
    keep_going: &dyn Fn() -> bool,
) -> Preparation {
    let mut result = Preparation::default();
    let endpoints = PlainRequest {
        method: "POST",
        path: "/client".to_string(),
        user_agent: CLIENT_AGENT.to_string(),
        body: Some(ENDPOINTS_PROBE.to_string()),
    };
    for _ in 0..PRECONNECT_ROUNDS {
        if !keep_going() {
            break;
        }
        if let Some(settings) = platform
            .server_info(endpoint)
            .and_then(|info| info.settings)
        {
            result.settings = Some(settings);
        }
        if !keep_going() {
            break;
        }
        platform.plain_http(endpoint, &endpoints);
        if !keep_going() {
            break;
        }
        if let Some(info) = platform.server_info(endpoint) {
            result.settings = info.settings.or(result.settings);
            if info.elapsed_ms < KNOWN_CONNECT_MS {
                result.ready = true;
                break;
            }
        }
    }
    result
}

pub(crate) fn prepare_game(
    ctx: &Context<'_>,
    dir: &str,
    live: Option<ClientSettings>,
) -> Result<(), GameSettingsError> {
    let entries = ctx
        .config
        .server
        .settings_for_join(live)
        .ini_entries()
        .ok_or(GameSettingsError::Unavailable)?;
    ctx.platform.sync_game_settings(dir, &entries)
}

pub(crate) fn start_game(ctx: &Context<'_>) -> Result<(), PlatformError> {
    ctx.platform.open_from_shell(&ctx.config.server.connect_uri)
}

pub fn run_action(
    ctx: &Context<'_>,
    detection: &Detection,
    id: ComponentId,
    action: Action,
) -> Result<(), PlatformError> {
    let offered = detection
        .states()
        .into_iter()
        .any(|state| state.id == id && state.actions.contains(&action));
    if !offered {
        return Err(PlatformError::Failed("action not available".to_string()));
    }
    let missing = || PlatformError::Failed("target missing".to_string());
    match (id, action) {
        (ComponentId::Gta, Action::OpenSteam) => {
            ctx.platform.open_uri(&ctx.config.gta.steam_install_uri)
        }
        (ComponentId::Gta, Action::OpenEpic) => ctx.platform.open_uri(&ctx.config.gta.epic_uri),
        (ComponentId::Gta, Action::OpenRockstar) => {
            let exe = detection
                .gta
                .rockstar_launcher
                .as_deref()
                .ok_or_else(missing)?;
            ctx.platform.start(exe, &[])
        }
        (ComponentId::Fivem, Action::FirstRun) => {
            let exe = detection.fivem.exe.as_deref().ok_or_else(missing)?;
            ctx.platform
                .open_from_shell(exe)
                .or_else(|_| ctx.platform.start(exe, &[]))
        }
        _ => Err(PlatformError::Failed("action not supported".to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::detect::fixtures;
    use crate::model::Settings;
    use crate::platform::fake::{Effect, FakePlatform};
    use crate::platform::Hive;

    const TS_URI: &str = "ts3server://voice.gvmp.de";
    const GAME_URI: &str = "fivem://connect/gig.gvmp.de";
    const PRECONNECT: [&str; 3] = [
        "http:GET /info.json @gig.gvmp.de:30120 [CitizenFX/1] ",
        "http:POST /client @gig.gvmp.de:30120 [CitizenFX/1] method=getEndpoints&token=00000000-0000-0000-0000-000000000000",
        "http:GET /info.json @gig.gvmp.de:30120 [CitizenFX/1] ",
    ];

    fn without_preconnect(calls: Vec<String>) -> Vec<String> {
        calls
            .into_iter()
            .filter(|call| !call.starts_with("http:"))
            .collect()
    }

    fn run(platform: &FakePlatform, ignore: &[Attention]) -> (PlayOutcome, Vec<PlayStep>) {
        let config = Config::embedded();
        let settings = Settings::default();
        let ctx = Context {
            platform,
            config: &config,
            settings: &settings,
        };
        let mut steps = Vec::new();
        let outcome = play(&ctx, ignore, &mut |step| steps.push(step)).unwrap();
        (outcome, steps)
    }

    fn all_running() -> FakePlatform {
        fixtures::complete()
            .pipe("discord-ipc-0")
            .process("ts3client_win64.exe")
            .port(15340)
    }

    #[test]
    fn refuses_to_start_while_components_are_missing() {
        let platform = fixtures::with_fivem(FakePlatform::new());
        let (outcome, steps) = run(&platform, &[]);
        assert_eq!(
            outcome,
            PlayOutcome::NotReady {
                missing: vec![
                    ComponentId::Gta,
                    ComponentId::Teamspeak,
                    ComponentId::VoicePlugin,
                    ComponentId::Discord
                ]
            }
        );
        assert_eq!(steps, vec![PlayStep::Checking]);
        assert!(platform.calls().is_empty());
    }

    #[test]
    fn connects_directly_when_everything_is_running() {
        let platform = all_running();
        let (outcome, steps) = run(&platform, &[]);
        assert_eq!(outcome, PlayOutcome::Started);
        assert_eq!(
            steps,
            vec![
                PlayStep::Checking,
                PlayStep::Discord,
                PlayStep::Teamspeak,
                PlayStep::Voice,
                PlayStep::Server,
                PlayStep::Game
            ]
        );
        assert_eq!(
            platform.calls(),
            vec![
                PRECONNECT[0].to_string(),
                PRECONNECT[1].to_string(),
                PRECONNECT[2].to_string(),
                format!("shell:{GAME_URI}")
            ]
        );
        assert_eq!(platform.slept_ms(), 0);
    }

    #[test]
    fn starts_discord_and_teamspeak_before_the_game() {
        let platform = fixtures::complete()
            .after_ms(1_500, Effect::Pipe("discord-ipc-0".to_string()))
            .on_uri(TS_URI, Effect::Process("ts3client_win64.exe".to_string()))
            .after_ms(4_000, Effect::Port(15340));
        let (outcome, _) = run(&platform, &[]);
        assert_eq!(outcome, PlayOutcome::Started);
        assert_eq!(
            without_preconnect(platform.calls()),
            vec![
                format!(
                    "start:{} --processStart Discord.exe",
                    fixtures::discord_update_exe()
                ),
                format!("uri:{TS_URI}"),
                format!("shell:{GAME_URI}"),
            ]
        );
        assert_eq!(platform.slept_ms(), 4_000);
    }

    #[test]
    fn reports_discord_that_never_comes_up() {
        let platform = fixtures::complete();
        let (outcome, _) = run(&platform, &[]);
        assert_eq!(
            outcome,
            PlayOutcome::Attention {
                attention: Attention::DiscordNotRunning
            }
        );
        assert_eq!(platform.slept_ms(), DISCORD_WAIT_MS);
        assert!(platform.calls().iter().all(|call| !call.contains(GAME_URI)));
    }

    #[test]
    fn reports_inactive_voice_plugin_quickly_when_teamspeak_already_runs() {
        let platform = fixtures::complete()
            .pipe("discord-ipc-0")
            .process("ts3client_win64.exe");
        let (outcome, _) = run(&platform, &[]);
        assert_eq!(
            outcome,
            PlayOutcome::Attention {
                attention: Attention::VoiceInactive
            }
        );
        assert_eq!(platform.slept_ms(), VOICE_WAIT_RUNNING_MS);
        assert!(platform.calls().is_empty());
    }

    #[test]
    fn stops_when_nobody_is_signed_in_to_discord() {
        let platform = fixtures::complete()
            .pipe_reply("discord-ipc-0", fixtures::discord_ready("{\"id\":\"0\"}"))
            .process("ts3client_win64.exe")
            .port(15340);
        let (outcome, steps) = run(&platform, &[]);
        assert_eq!(
            outcome,
            PlayOutcome::Attention {
                attention: Attention::DiscordSignedOut
            }
        );
        assert_eq!(steps, vec![PlayStep::Checking, PlayStep::Discord]);
        assert_eq!(platform.slept_ms(), DISCORD_LOGIN_WAIT_RUNNING_MS);
        assert!(platform.calls().is_empty());

        let (ignored, _) = run(&platform, &[Attention::DiscordSignedOut]);
        assert_eq!(ignored, PlayOutcome::Started);
    }

    #[test]
    fn continues_with_a_signed_in_discord_account() {
        let user = "{\"id\":\"42\",\"username\":\"example\"}";
        let platform = fixtures::complete()
            .pipe_reply("discord-ipc-0", fixtures::discord_ready(user))
            .process("ts3client_win64.exe")
            .port(15340);
        let (outcome, _) = run(&platform, &[]);
        assert_eq!(outcome, PlayOutcome::Started);
        assert_eq!(platform.slept_ms(), 0);
    }

    #[test]
    fn sends_a_running_teamspeak_to_the_server() {
        let platform = all_running()
            .local(
                15340,
                fixtures::TEAMSPEAK_ID_PATH,
                fixtures::TEAMSPEAK_ELSEWHERE,
            )
            .on_uri(
                TS_URI,
                Effect::Local(
                    15340,
                    fixtures::TEAMSPEAK_ID_PATH.to_string(),
                    Some(fixtures::teamspeak_connected()),
                ),
            );
        let (outcome, steps) = run(&platform, &[]);
        assert_eq!(outcome, PlayOutcome::Started);
        assert!(steps.contains(&PlayStep::TeamspeakServer));
        assert_eq!(
            without_preconnect(platform.calls()),
            vec![format!("uri:{TS_URI}"), format!("shell:{GAME_URI}")]
        );
        assert_eq!(platform.slept_ms(), 0);
    }

    #[test]
    fn waits_for_a_freshly_started_teamspeak_to_join_the_server() {
        let platform = fixtures::complete()
            .pipe("discord-ipc-0")
            .on_uri(TS_URI, Effect::Process("ts3client_win64.exe".to_string()))
            .after_ms(4_000, Effect::Port(15340))
            .after_ms(
                4_000,
                Effect::Local(
                    15340,
                    fixtures::TEAMSPEAK_ID_PATH.to_string(),
                    Some(fixtures::TEAMSPEAK_ELSEWHERE.to_string()),
                ),
            )
            .after_ms(
                6_500,
                Effect::Local(
                    15340,
                    fixtures::TEAMSPEAK_ID_PATH.to_string(),
                    Some(fixtures::teamspeak_connected()),
                ),
            );
        let (outcome, _) = run(&platform, &[]);
        assert_eq!(outcome, PlayOutcome::Started);
        assert_eq!(
            without_preconnect(platform.calls()),
            vec![format!("uri:{TS_URI}"), format!("shell:{GAME_URI}")]
        );
        assert_eq!(platform.slept_ms(), 6_500);
    }

    #[test]
    fn reports_a_teamspeak_that_stays_off_the_server() {
        let platform = all_running().local(
            15340,
            fixtures::TEAMSPEAK_ID_PATH,
            fixtures::TEAMSPEAK_ELSEWHERE,
        );
        let (outcome, _) = run(&platform, &[]);
        assert_eq!(
            outcome,
            PlayOutcome::Attention {
                attention: Attention::TeamspeakNotConnected
            }
        );
        assert_eq!(platform.slept_ms(), TEAMSPEAK_SERVER_WAIT_MS);
        assert!(platform.calls().iter().all(|call| !call.contains(GAME_URI)));

        let (ignored, steps) = run(&platform, &[Attention::TeamspeakNotConnected]);
        assert_eq!(ignored, PlayOutcome::Started);
        assert!(!steps.contains(&PlayStep::TeamspeakServer));
    }

    #[test]
    fn falls_back_to_the_teamspeak_executable_without_protocol_handler() {
        let platform = fixtures::complete()
            .pipe("discord-ipc-0")
            .failing_uri(TS_URI)
            .on_start("ts3client_win64.exe", Effect::Port(15340));
        let (outcome, _) = run(&platform, &[]);
        assert_eq!(outcome, PlayOutcome::Started);
        assert_eq!(
            without_preconnect(platform.calls()),
            vec![
                format!("uri-failed:{TS_URI}"),
                format!("start:{}\\ts3client_win64.exe {TS_URI}", fixtures::TS_DIR),
                format!("shell:{GAME_URI}"),
            ]
        );
    }

    #[test]
    fn reports_discord_immediately_when_it_cannot_be_started() {
        let platform = fixtures::complete().failing_start("Update.exe");
        let (outcome, _) = run(&platform, &[]);
        assert_eq!(
            outcome,
            PlayOutcome::Attention {
                attention: Attention::DiscordNotRunning
            }
        );
        assert_eq!(platform.slept_ms(), 0);
    }

    #[test]
    fn game_start_failure_is_an_error() {
        let platform = all_running().failing_shell(GAME_URI);
        let config = Config::embedded();
        let settings = Settings::default();
        let ctx = Context {
            platform: &platform,
            config: &config,
            settings: &settings,
        };
        assert!(play(&ctx, &[], &mut |_| {}).is_err());
    }

    #[test]
    fn ignoring_attentions_skips_their_checks() {
        let platform = fixtures::complete();
        let (outcome, steps) = run(
            &platform,
            &[Attention::DiscordNotRunning, Attention::VoiceInactive],
        );
        assert_eq!(outcome, PlayOutcome::Started);
        assert_eq!(
            steps,
            vec![PlayStep::Checking, PlayStep::Server, PlayStep::Game]
        );
        assert_eq!(
            without_preconnect(platform.calls()),
            vec![format!("shell:{GAME_URI}")]
        );
    }

    #[test]
    fn refuses_to_start_without_registered_fivem_link() {
        let platform = all_running().registry(
            Hive::CurrentUser,
            "Software\\Classes\\FiveM.ProtocolHandler\\shell\\open\\command",
            "",
            "",
        );
        let (outcome, _) = run(&platform, &[]);
        assert_eq!(
            outcome,
            PlayOutcome::NotReady {
                missing: vec![ComponentId::Fivem]
            }
        );
        assert!(platform.calls().is_empty());
    }

    #[test]
    fn repeats_the_preparation_once_when_the_server_still_answers_slowly() {
        let platform = all_running().slow_http();
        let (outcome, _) = run(&platform, &[]);
        assert_eq!(outcome, PlayOutcome::Started);
        let calls = platform.calls();
        assert_eq!(calls.len(), 7);
        assert_eq!(calls[..3], PRECONNECT.map(str::to_string));
        assert_eq!(calls[3..6], PRECONNECT.map(str::to_string));
        assert_eq!(calls[6], format!("shell:{GAME_URI}"));
    }

    #[test]
    fn uses_the_latest_complete_server_profile_and_keeps_it_for_a_retry() {
        const FIRST: &str = r#"{"vars":{"sv_enforceGameBuild":"3407","sv_defaultGameBuild":"3751","sv_pureLevel":"1","sv_poolSizesIncrease":""}}"#;
        const SECOND: &str = r#"{"vars":{"sv_enforceGameBuild":"3788","sv_defaultGameBuild":"3889","sv_pureLevel":"2","sv_poolSizesIncrease":"{\"TxdStore\":6000,\"FragmentStore\":25000}"}}"#;
        let platform = all_running()
            .info_response(FIRST)
            .info_response(SECOND)
            .info_response("{}")
            .info_response("invalid")
            .info_response(FIRST)
            .info_response("{}");
        let config = Config::embedded();
        let settings = Settings::default();
        let ctx = Context {
            platform: &platform,
            config: &config,
            settings: &settings,
        };
        let dir = winpath::parent(&fixtures::fivem_exe()).unwrap().to_string();
        let join = || {
            assert_eq!(play(&ctx, &[], &mut |_| {}).unwrap(), PlayOutcome::Started);
            platform.game_settings(&dir).unwrap()
        };
        let updated = join();
        assert_eq!(updated["SavedBuildNumber"], "3788");
        assert_eq!(updated["DefaultBuild"], "3889");
        assert_eq!(updated["PureLevel"], "2");
        assert_eq!(
            updated["PoolSizesIncrease"],
            r#"{"FragmentStore":25000,"TxdStore":6000}"#
        );
        assert_eq!(join(), updated);
        let new_profile = join();
        assert_eq!(new_profile["DefaultBuild"], "3751");
        assert_eq!(new_profile["PoolSizesIncrease"], "{}");
    }

    #[test]
    fn an_incomplete_first_reply_never_overrides_part_of_the_fallback() {
        let platform = all_running()
            .info_response("{}")
            .info_response(r#"{"vars":{"sv_pureLevel":"2","sv_enforceGameBuild":"3407"}}"#);
        assert_eq!(run(&platform, &[]).0, PlayOutcome::Started);
        let dir = winpath::parent(&fixtures::fivem_exe()).unwrap().to_string();
        let values = platform.game_settings(&dir).unwrap();
        assert_eq!(values["SavedBuildNumber"], "3751");
        assert_eq!(values["PureLevel"], "1");
    }

    #[test]
    fn prepares_the_registered_installation_before_joining() {
        let platform = all_running().process(r"D:\Another installation\FiveM.exe");
        assert_eq!(run(&platform, &[]).0, PlayOutcome::Started);
        let dir = winpath::parent(&fixtures::fivem_exe()).unwrap().to_string();
        let values = platform.game_settings(&dir).unwrap();
        assert_eq!(values.len(), 4);
        assert_eq!(values["SavedBuildNumber"], "3751");
        assert_eq!(values["DefaultBuild"], "3889");
        assert_eq!(values["PureLevel"], "1");
        assert_eq!(values["PoolSizesIncrease"], r#"{"FragmentStore":30000}"#);
        assert!(platform.game_settings(r"D:\Another installation").is_none());
        let running = platform.process(&fixtures::fivem_exe());
        assert_eq!(run(&running, &[]).0, PlayOutcome::Started);
    }

    #[test]
    fn settings_problems_cannot_be_ignored_and_do_not_close_a_running_session() {
        let dir = winpath::parent(&fixtures::fivem_exe()).unwrap().to_string();
        let game = winpath::join(
            &dir,
            r"FiveM.app\data\cache\subprocess\FiveM_b3889_GTAProcess.exe",
        );
        for (platform, attention) in [
            (
                all_running().process(&game),
                Attention::FivemRestartRequired,
            ),
            (
                all_running().settings_unavailable(),
                Attention::FivemSettingsFailed,
            ),
        ] {
            assert_eq!(
                run(&platform, &[attention]).0,
                PlayOutcome::Attention { attention }
            );
            assert!(without_preconnect(platform.calls()).is_empty());
            assert!(platform.game_settings(&dir).is_none());
        }
    }

    #[test]
    fn never_starts_the_game_as_a_child_of_the_launcher() {
        let platform = all_running();
        run(&platform, &[]);
        assert!(platform
            .calls()
            .iter()
            .all(|call| !call.starts_with("start:") && !call.starts_with("uri:")));
    }

    #[test]
    fn runs_only_actions_that_are_currently_offered() {
        let config = Config::embedded();
        let settings = Settings::default();
        let platform = FakePlatform::new()
            .file(&fixtures::fivem_exe())
            .file("C:\\Program Files (x86)\\Steam\\steam.exe");
        let ctx = Context {
            platform: &platform,
            config: &config,
            settings: &settings,
        };
        let detection = detect::detect(&ctx);
        assert!(run_action(&ctx, &detection, ComponentId::Fivem, Action::FirstRun).is_ok());
        assert!(run_action(&ctx, &detection, ComponentId::Gta, Action::OpenSteam).is_ok());
        assert!(run_action(&ctx, &detection, ComponentId::Gta, Action::OpenEpic).is_err());
        assert!(run_action(&ctx, &detection, ComponentId::Discord, Action::FirstRun).is_err());
        assert_eq!(
            platform.calls(),
            vec![
                format!("shell:{}", fixtures::fivem_exe()),
                "uri:steam://install/271590".to_string(),
            ]
        );
    }
}
