use serde::Serialize;

use crate::config::ServerConfig;
use crate::detect::{Context, Detection};
use crate::launch;
use crate::platform::{PlainRequest, Platform};
use crate::winpath;

const POLL_MS: u64 = 500;
const TIMEOUT_MS: u64 = 600_000;
const FOLLOW_TIMEOUT_MS: u64 = 10_800_000;
const START_GRACE_MS: u64 = 120_000;
const REFRESH_MS: u64 = 100_000;
const BUSY_RETRY_MS: u64 = 15_000;
const BUSY_RETRY_LIMIT: u32 = 40;
const ERROR_CONTEXT_LINES: usize = 8;
const SESSION_POLL_MS: u64 = 1_000;
const PROCESS_CHECK_MS: u64 = 5_000;
const LOSS_SETTLE_MS: u64 = 3_000;
const COUNTDOWN_SECONDS: u32 = 10;
const CLOSE_WAIT_MS: u64 = 10_000;
const TERMINATE_WAIT_MS: u64 = 5_000;
const CLOSE_BLOCKED_WAIT_MS: u64 = 300_000;
const SERVER_POLL_MS: u64 = 5_000;
const SERVER_WAIT_MS: u64 = 1_800_000;
const MAX_QUICK_REJOINS: u32 = 5;
const STABLE_SESSION_MS: u64 = 600_000;
const TAIL_BYTES: u64 = 64 * 1024;
const LOG_PREFIX: &str = "citizenfx_log_";
const LOG_SUFFIX: &str = ".log";
const ERROR_MARKER: &str = "OnConnectionError:";
const REJECTION_MARKER: &str = "ticket authorization failed. (4)";
const CONNECTED_MARKER: &str = "Received connectOK";
const ATTEMPT_MARKERS: [&str; 2] = ["Requesting server variables", "Requesting server endpoints"];
const LOSS_MARKER: &str = "Killing network: ";
const LOSS_END_MARKER: &str = "Killing network, stage 2";
const TIMEOUT_HINTS: [&str; 2] = ["Timed out", "timed out"];

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LogMark {
    pub name: Option<String>,
    pub length: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LossReason {
    Restart,
    ConnectionLost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SessionEvent {
    Connected,
    Lost { reason: LossReason, seconds: u32 },
    Closing,
    CloseBlocked,
    WaitingForServer,
    Starting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WatchOutcome {
    Connected,
    StillRejected,
    ServerStarting,
    ServerInfoFailed,
    OtherError,
    StartFailed,
    TimedOut,
    Stopped,
    DiscordMissing,
    GameClosed,
    Kicked,
    CloseBlocked,
    ServerUnreachable,
    GaveUp,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct WatchOptions<'a> {
    pub max_retries: u32,
    pub game_dir: Option<&'a str>,
    pub spread_ms: u64,
}

pub fn logs_dir(detection: &Detection) -> Option<String> {
    detection
        .fivem
        .dir()
        .map(|dir| winpath::join(dir, "FiveM.app\\logs"))
}

fn newest_log(platform: &dyn Platform, dir: &str) -> Option<String> {
    platform
        .list_dir(dir)
        .into_iter()
        .filter(|name| {
            let lower = name.to_ascii_lowercase();
            lower.starts_with(LOG_PREFIX) && lower.ends_with(LOG_SUFFIX)
        })
        .max_by_key(|name| name.to_ascii_lowercase())
}

fn last_line_end(bytes: &[u8]) -> Option<usize> {
    bytes.iter().rposition(|byte| *byte == b'\n')
}

fn complete_length(platform: &dyn Platform, path: &str) -> u64 {
    let Some(length) = platform.file_len(path) else {
        return 0;
    };
    let start = length.saturating_sub(TAIL_BYTES);
    match platform.read_from(path, start) {
        Some(tail) => match last_line_end(&tail) {
            Some(end) => start + end as u64 + 1,
            None if start == 0 => 0,
            None => length,
        },
        None => length,
    }
}

pub fn mark(platform: &dyn Platform, dir: &str) -> LogMark {
    let name = newest_log(platform, dir);
    let length = name
        .as_deref()
        .map(|name| complete_length(platform, &winpath::join(dir, name)))
        .unwrap_or(0);
    LogMark { name, length }
}

struct LogReader<'a> {
    platform: &'a dyn Platform,
    dir: &'a str,
    name: Option<String>,
    offset: u64,
}

impl<'a> LogReader<'a> {
    fn new(platform: &'a dyn Platform, dir: &'a str, mark: LogMark) -> Self {
        Self {
            platform,
            dir,
            name: mark.name,
            offset: mark.length,
        }
    }

    fn skip_to_end(&mut self) {
        let mark = mark(self.platform, self.dir);
        self.name = mark.name;
        self.offset = mark.length;
    }

    fn fresh_lines(&mut self) -> Vec<String> {
        let Some(current) = newest_log(self.platform, self.dir) else {
            return Vec::new();
        };
        if self.name.as_deref() != Some(current.as_str()) {
            self.name = Some(current.clone());
            self.offset = 0;
        }
        let path = winpath::join(self.dir, &current);
        let Some(bytes) = self.platform.read_from(&path, self.offset) else {
            return Vec::new();
        };
        let Some(end) = last_line_end(&bytes) else {
            return Vec::new();
        };
        self.offset += end as u64 + 1;
        String::from_utf8_lossy(&bytes[..=end])
            .lines()
            .map(str::to_string)
            .collect()
    }
}

fn check_active(keep_going: &dyn Fn() -> bool) -> Result<(), WatchOutcome> {
    if keep_going() {
        Ok(())
    } else {
        Err(WatchOutcome::Stopped)
    }
}

fn start_if_active(ctx: &Context<'_>, keep_going: &dyn Fn() -> bool) -> Result<(), WatchOutcome> {
    check_active(keep_going)?;
    launch::start_game(ctx).map_err(|_| WatchOutcome::StartFailed)
}

fn pause(
    platform: &dyn Platform,
    ms: u64,
    keep_going: &dyn Fn() -> bool,
) -> Result<(), WatchOutcome> {
    let mut waited = 0;
    while waited < ms {
        check_active(keep_going)?;
        let step = POLL_MS.min(ms - waited);
        platform.sleep_ms(step);
        waited += step;
    }
    check_active(keep_going)
}

fn wait_until_gone(
    platform: &dyn Platform,
    game_dir: &str,
    timeout_ms: u64,
    keep_going: &dyn Fn() -> bool,
) -> Result<bool, WatchOutcome> {
    let mut waited = 0;
    loop {
        if platform.processes_in(game_dir) == 0 {
            return Ok(true);
        }
        if waited >= timeout_ms {
            return Ok(false);
        }
        pause(platform, POLL_MS, keep_going)?;
        waited += POLL_MS;
    }
}

fn close_game_while(
    platform: &dyn Platform,
    game_dir: &str,
    keep_going: &dyn Fn() -> bool,
) -> Result<bool, WatchOutcome> {
    if platform.processes_in(game_dir) == 0 {
        return Ok(true);
    }
    check_active(keep_going)?;
    platform.close_windows_in(game_dir);
    if wait_until_gone(platform, game_dir, CLOSE_WAIT_MS, keep_going)? {
        return Ok(true);
    }
    check_active(keep_going)?;
    platform.terminate_in(game_dir);
    wait_until_gone(platform, game_dir, TERMINATE_WAIT_MS, keep_going)
}

pub fn close_game(platform: &dyn Platform, game_dir: &str) -> bool {
    close_game_while(platform, game_dir, &|| true).unwrap_or(false)
}

fn wait_for_server(
    platform: &dyn Platform,
    endpoint: &str,
    keep_going: &dyn Fn() -> bool,
) -> Result<(), WatchOutcome> {
    let probe = PlainRequest {
        method: "GET",
        path: "/info.json".to_string(),
        user_agent: launch::CLIENT_AGENT.to_string(),
        body: None,
    };
    let mut waited = 0;
    loop {
        check_active(keep_going)?;
        let answered = platform
            .plain_http(endpoint, &probe)
            .is_some_and(|reply| reply.status == Some(200));
        if answered {
            return Ok(());
        }
        if waited >= SERVER_WAIT_MS {
            return Err(WatchOutcome::ServerUnreachable);
        }
        pause(platform, SERVER_POLL_MS, keep_going)?;
        waited += SERVER_POLL_MS;
    }
}

fn is_restart(server: &ServerConfig, text: &str) -> bool {
    server
        .restart_markers
        .iter()
        .any(|marker| text.contains(marker.as_str()))
}

fn loss_reason(server: &ServerConfig, lines: &[String]) -> Option<LossReason> {
    let text = lines.join("\n");
    if is_restart(server, &text) {
        Some(LossReason::Restart)
    } else if TIMEOUT_HINTS.iter().any(|hint| text.contains(hint)) {
        Some(LossReason::ConnectionLost)
    } else {
        None
    }
}

fn await_connection(
    ctx: &Context<'_>,
    reader: &mut LogReader<'_>,
    options: &WatchOptions<'_>,
    busy_limit: u32,
    keep_going: &dyn Fn() -> bool,
) -> Result<Vec<String>, WatchOutcome> {
    let platform = ctx.platform;
    let server = &ctx.config.server;
    let endpoint = server.preconnect_endpoint.as_deref();
    let timeout = if options.game_dir.is_some() {
        FOLLOW_TIMEOUT_MS
    } else {
        TIMEOUT_MS
    };
    let mut attempt_seen = false;
    let mut since_refresh = 0;
    let mut since_check = 0;
    let mut elapsed = 0;
    let mut retries = 0;
    let mut busy_retries = 0;
    let mut resend_at = None;
    let mut waited = 0;
    loop {
        if waited >= timeout {
            return Err(WatchOutcome::TimedOut);
        }
        pause(platform, POLL_MS, keep_going)?;
        waited += POLL_MS;
        elapsed += POLL_MS;
        since_refresh += POLL_MS;
        since_check += POLL_MS;
        if let (Some(endpoint), false, true) = (endpoint, attempt_seen, since_refresh >= REFRESH_MS)
        {
            launch::preconnect_while(platform, endpoint, keep_going);
            check_active(keep_going)?;
            since_refresh = 0;
        }
        if let (Some(game_dir), true, true) = (
            options.game_dir,
            elapsed >= START_GRACE_MS,
            since_check >= PROCESS_CHECK_MS,
        ) {
            since_check = 0;
            if platform.processes_in(game_dir) == 0 {
                return Err(WatchOutcome::GameClosed);
            }
        }

        let mut lines = reader.fresh_lines();
        for (index, line) in lines.iter().enumerate() {
            let Some((_, error)) = line.split_once(ERROR_MARKER) else {
                if line.contains(CONNECTED_MARKER) {
                    // A disconnect can already follow connectOK in the same read.
                    return Ok(lines.split_off(index + 1));
                }
                // FiveM still has to resolve endpoints and load server data before connectOK.
                if ATTEMPT_MARKERS.iter().any(|marker| line.contains(marker)) {
                    attempt_seen = true;
                    resend_at = None;
                }
                continue;
            };
            if line.contains(REJECTION_MARKER) {
                if retries >= options.max_retries {
                    return Err(WatchOutcome::StillRejected);
                }
                resend_at = Some(elapsed);
                retries += 1;
                waited = 0;
                continue;
            }
            let continuation = lines[index + 1..]
                .iter()
                .take_while(|line| !line.contains(ERROR_MARKER));
            let context = std::iter::once(line)
                .chain(continuation)
                .take(ERROR_CONTEXT_LINES)
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join("\n");
            if server
                .discord_rejection_marker
                .as_deref()
                .is_some_and(|marker| context.contains(marker))
            {
                return Err(WatchOutcome::DiscordMissing);
            }
            let busy = server
                .busy_markers
                .iter()
                .any(|marker| context.contains(marker.as_str()));
            if !busy || busy_retries >= busy_limit {
                let error = error.trim_start();
                if error.starts_with("Failed to fetch server variables.")
                    || error.starts_with("Failed to fetch /info.json to obtain policy metadata.")
                {
                    return Err(WatchOutcome::ServerInfoFailed);
                }
                if busy
                    && (context.contains("The server is starting up")
                        || is_restart(server, &context))
                {
                    return Err(WatchOutcome::ServerStarting);
                }
                return Err(WatchOutcome::OtherError);
            }
            busy_retries += 1;
            resend_at = Some(elapsed + BUSY_RETRY_MS);
            waited = 0;
        }
        // A fresh attempt or confirmation may arrive on the very poll when a retry is due.
        if resend_at.is_some_and(|at| elapsed >= at) {
            resend_at = None;
            start_if_active(ctx, keep_going)?;
        }
    }
}

fn follow_session(
    ctx: &Context<'_>,
    reader: &mut LogReader<'_>,
    mut pending: Vec<String>,
    game_dir: &str,
    keep_going: &dyn Fn() -> bool,
) -> Result<(LossReason, u64), WatchOutcome> {
    let platform = ctx.platform;
    let mut lasted = 0;
    let mut since_check = 0;
    let mut loss: Option<(Vec<String>, u64)> = None;
    loop {
        pause(platform, SESSION_POLL_MS, keep_going)?;
        lasted += SESSION_POLL_MS;

        let mut complete = false;
        for line in pending.drain(..).chain(reader.fresh_lines()) {
            match loss.as_mut() {
                Some(_) if line.contains(LOSS_END_MARKER) => {
                    complete = true;
                    break;
                }
                Some((lines, _)) => lines.push(line),
                None if line.contains(LOSS_MARKER) => loss = Some((vec![line], 0)),
                None => {}
            }
        }
        if let Some((lines, age)) = loss.as_mut() {
            *age += SESSION_POLL_MS;
            if complete || *age >= LOSS_SETTLE_MS {
                return loss_reason(&ctx.config.server, lines)
                    .map(|reason| (reason, lasted))
                    .ok_or(WatchOutcome::Kicked);
            }
            continue;
        }

        since_check += SESSION_POLL_MS;
        if since_check >= PROCESS_CHECK_MS {
            since_check = 0;
            if platform.processes_in(game_dir) == 0 {
                return Err(WatchOutcome::GameClosed);
            }
        }
    }
}

fn rejoin(
    ctx: &Context<'_>,
    reader: &mut LogReader<'_>,
    game_dir: &str,
    spread_ms: u64,
    reason: LossReason,
    keep_going: &dyn Fn() -> bool,
    on_event: &mut dyn FnMut(SessionEvent),
) -> Result<(), WatchOutcome> {
    let platform = ctx.platform;
    on_event(SessionEvent::Lost {
        reason,
        seconds: COUNTDOWN_SECONDS,
    });
    pause(platform, u64::from(COUNTDOWN_SECONDS) * 1000, keep_going)?;

    on_event(SessionEvent::Closing);
    if !close_game_while(platform, game_dir, keep_going)? {
        on_event(SessionEvent::CloseBlocked);
        if !wait_until_gone(platform, game_dir, CLOSE_BLOCKED_WAIT_MS, keep_going)? {
            return Err(WatchOutcome::CloseBlocked);
        }
    }

    on_event(SessionEvent::WaitingForServer);
    let endpoint = ctx.config.server.preconnect_endpoint.as_deref();
    if let Some(endpoint) = endpoint {
        wait_for_server(platform, endpoint, keep_going)?;
    }
    pause(platform, spread_ms, keep_going)?;

    on_event(SessionEvent::Starting);
    reader.skip_to_end();
    let live = endpoint
        .and_then(|endpoint| launch::preconnect_while(platform, endpoint, keep_going).settings);
    check_active(keep_going)?;
    launch::prepare_game(ctx, game_dir, live).map_err(|_| WatchOutcome::StartFailed)?;
    start_if_active(ctx, keep_going)
}

pub fn watch(
    ctx: &Context<'_>,
    logs: &str,
    mark: LogMark,
    options: &WatchOptions<'_>,
    keep_going: &dyn Fn() -> bool,
    on_event: &mut dyn FnMut(SessionEvent),
) -> WatchOutcome {
    let mut reader = LogReader::new(ctx.platform, logs, mark);
    let mut busy_limit = 0;
    let mut quick_rejoins = 0;
    loop {
        let pending = match await_connection(ctx, &mut reader, options, busy_limit, keep_going) {
            Ok(lines) => lines,
            Err(outcome) => return outcome,
        };
        on_event(SessionEvent::Connected);
        let Some(game_dir) = options.game_dir else {
            return WatchOutcome::Connected;
        };
        let (reason, lasted) = match follow_session(ctx, &mut reader, pending, game_dir, keep_going)
        {
            Ok(loss) => loss,
            Err(outcome) => return outcome,
        };
        if lasted >= STABLE_SESSION_MS {
            quick_rejoins = 0;
        }
        if quick_rejoins >= MAX_QUICK_REJOINS {
            return WatchOutcome::GaveUp;
        }
        quick_rejoins += 1;
        let restarted = rejoin(
            ctx,
            &mut reader,
            game_dir,
            options.spread_ms,
            reason,
            keep_going,
            on_event,
        );
        if let Err(outcome) = restarted {
            return outcome;
        }
        busy_limit = BUSY_RETRY_LIMIT;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::detect::{self, fixtures};
    use crate::model::Settings;
    use crate::platform::fake::{Effect, FakePlatform, LOCAL};

    const LINK: &str = "fivem://connect/gig.gvmp.de";
    const GAME: &str = "shell:fivem://connect/gig.gvmp.de";
    const DISCORD: &str = "[     25140] [b3889_GTAProce]  UV loop: httpClient/ OnConnectionError: Connection rejected by server: Bitte verknüpfe deinen Discord-Account mit FiveM und versuche es erneut.\n";
    const UNKNOWN: &str = "[     25140] [b3889_GTAProce]  UV loop: httpClient/ OnConnectionError: Connection rejected by server: Du stehst nicht auf der Liste.\n";
    const SHUTDOWN: &str = "[    124828] [b3889_GTAProce]             MainThrd/ Error: [md]# Disconnected by server\n[    124828] [b3889_GTAProce]             MainThrd/ Server shutting down: Quit command executed.\n[    124859] [b3889_GTAProce]             MainThrd/ Killing network: [md]# Disconnected by server\n[    124859] [b3889_GTAProce]             MainThrd/ Server shutting down: Quit command executed.\n[    124922] [b3889_GTAProce]             MainThrd/ Killing network, stage 2...\n";
    const RESTART_KICK: &str = "[    498235] [b3889_GTAProce]             MainThrd/ Killing network: [md]# Disconnected by server\n[    498235] [b3889_GTAProce]             MainThrd/ GVMP — Du wurdest gekickt (kein Bann)\n[    498235] [b3889_GTAProce]             MainThrd/ \n[    498235] [b3889_GTAProce]             MainThrd/ Grund: Server-Neustart: Hotfix: Fehlende Kleidung\n[    498235] [b3889_GTAProce]             MainThrd/ Kategorie: Server-Neustart\n[    498266] [b3889_GTAProce]             MainThrd/ Killing network, stage 2...\n";
    const ADMIN_KICK: &str = "[    498235] [b3889_GTAProce]             MainThrd/ Killing network: [md]# Disconnected by server\n[    498235] [b3889_GTAProce]             MainThrd/ GVMP — Du wurdest gekickt (kein Bann)\n[    498235] [b3889_GTAProce]             MainThrd/ \n[    498235] [b3889_GTAProce]             MainThrd/ Grund: Störung des Rollenspiels\n[    498235] [b3889_GTAProce]             MainThrd/ Kategorie: Regelverstoß\n[    498266] [b3889_GTAProce]             MainThrd/ Killing network, stage 2...\n";
    const TIMED_OUT: &str = "[    498235] [b3889_GTAProce]             MainThrd/ Killing network: [md]# Timed out\n[    498235] [b3889_GTAProce]             MainThrd/ Client -> server connection timed out. Please try again later.\n[    498266] [b3889_GTAProce]             MainThrd/ Killing network, stage 2...\n";
    const FIRST_LOG: &str = "CitizenFX_log_2026-11-28T173353.log";
    const SECOND_LOG: &str = "CitizenFX_log_2026-11-28T181500.log";
    const REJECTED: &str = "[     25140] [b3889_GTAProce]  UV loop: httpClient/ OnConnectionError: Connection rejected by server: CitizenFX ticket authorization failed. (4)\n";
    const VARIABLES: &str = "[     23953] [b3889_GTAProce]        CrBrowserMain/ OnConnectionProgress: Requesting server variables...\n";
    const CONNECTED: &str =
        "[     49718] [b3889_GTAProce]                67624/ ^2Received connectOK: ServerID 719, SlotID 128, HostID 65535\n";
    const STARTING: &str = "[     25140] [b3889_GTAProce]  UV loop: httpClient/ OnConnectionError: Connection rejected by server: The server is starting up.\n";
    const ENDPOINTS: &str = "OnConnectionProgress: Requesting server endpoints...\n";
    const METADATA_FAILED: &str =
        "OnConnectionError: Failed to fetch /info.json to obtain policy metadata.\n";

    fn dir() -> String {
        format!("{LOCAL}\\FiveM\\FiveM.app\\logs")
    }

    fn log(name: &str) -> String {
        format!("{}\\{name}", dir())
    }

    fn game_dir() -> String {
        format!("{LOCAL}\\FiveM")
    }

    fn watch(platform: &FakePlatform, mark: LogMark, max_retries: u32) -> WatchOutcome {
        let config = Config::embedded();
        let settings = Settings::default();
        let ctx = Context {
            platform,
            config: &config,
            settings: &settings,
        };
        let options = WatchOptions {
            max_retries,
            ..WatchOptions::default()
        };
        super::watch(&ctx, &dir(), mark, &options, &|| true, &mut |_| {})
    }

    fn follow(
        platform: &FakePlatform,
        keep_going: &dyn Fn() -> bool,
    ) -> (WatchOutcome, Vec<SessionEvent>) {
        let config = Config::embedded();
        let settings = Settings::default();
        let ctx = Context {
            platform,
            config: &config,
            settings: &settings,
        };
        let game = game_dir();
        let options = WatchOptions {
            max_retries: 2,
            game_dir: Some(&game),
            spread_ms: 0,
        };
        let mut events = Vec::new();
        let outcome = super::watch(
            &ctx,
            &dir(),
            LogMark::default(),
            &options,
            keep_going,
            &mut |event| events.push(event),
        );
        (outcome, events)
    }

    fn playing() -> FakePlatform {
        FakePlatform::new()
            .process(&fixtures::fivem_exe())
            .on_shell(LINK, Effect::Process(fixtures::fivem_exe()))
    }

    fn actions(platform: &FakePlatform) -> Vec<String> {
        platform
            .calls()
            .into_iter()
            .filter(|call| !call.starts_with("http:"))
            .collect()
    }

    fn lost(reason: LossReason) -> SessionEvent {
        SessionEvent::Lost {
            reason,
            seconds: COUNTDOWN_SECONDS,
        }
    }

    #[test]
    fn finds_the_log_folder_next_to_fivem() {
        let config = Config::embedded();
        let settings = Settings::default();
        let platform = fixtures::with_fivem(FakePlatform::new());
        let detection = detect::detect(&Context {
            platform: &platform,
            config: &config,
            settings: &settings,
        });
        assert_eq!(logs_dir(&detection), Some(dir()));
    }

    #[test]
    fn marks_the_newest_log_up_to_its_last_complete_line() {
        let platform = FakePlatform::new()
            .file_with(&log("CitizenFX_log_2026-11-27T235017.log"), "old\n")
            .file_with(
                &log("CitizenFX_log_2026-11-28T173353.log"),
                "one\ntwo\npart",
            )
            .file_with(&log("other.txt"), "ignored\n");
        assert_eq!(
            mark(&platform, &dir()),
            LogMark {
                name: Some("CitizenFX_log_2026-11-28T173353.log".to_string()),
                length: 8
            }
        );
        assert_eq!(mark(&FakePlatform::new(), &dir()), LogMark::default());
    }

    #[test]
    fn sends_the_link_again_after_a_rejected_first_attempt() {
        let file = log("CitizenFX_log_2026-11-28T173353.log");
        let platform = FakePlatform::new()
            .after_ms(
                3_000,
                Effect::Write(file.clone(), format!("{VARIABLES}{REJECTED}")),
            )
            .after_ms(
                6_000,
                Effect::Write(file, format!("{VARIABLES}{REJECTED}{VARIABLES}{CONNECTED}")),
            );
        assert_eq!(
            watch(&platform, LogMark::default(), 2),
            WatchOutcome::Connected
        );
        assert_eq!(platform.calls(), vec![GAME.to_string()]);
        assert_eq!(platform.slept_ms(), 6_000);
    }

    #[test]
    fn stays_quiet_when_the_first_attempt_works() {
        let file = log("CitizenFX_log_2026-11-28T173353.log");
        let platform = FakePlatform::new().after_ms(
            2_000,
            Effect::Write(file, format!("{VARIABLES}{CONNECTED}")),
        );
        assert_eq!(
            watch(&platform, LogMark::default(), 2),
            WatchOutcome::Connected
        );
        assert!(platform.calls().is_empty());
    }

    #[test]
    fn reports_a_failed_download_after_requesting_endpoints() {
        let file = log(FIRST_LOG);
        let error = "OnConnectionError: failure downloading resource example\n";
        let platform = FakePlatform::new()
            .after_ms(
                1_000,
                Effect::Write(file.clone(), format!("{VARIABLES}{ENDPOINTS}")),
            )
            .after_ms(
                3_000,
                Effect::Write(file, format!("{VARIABLES}{ENDPOINTS}{error}")),
            );
        assert_eq!(
            watch(&platform, LogMark::default(), 2),
            WatchOutcome::OtherError
        );
        assert!(platform.calls().is_empty());
    }

    #[test]
    fn waits_for_connect_ok_after_requesting_endpoints() {
        let file = log(FIRST_LOG);
        let platform = FakePlatform::new()
            .after_ms(1_000, Effect::Write(file.clone(), ENDPOINTS.to_string()))
            .after_ms(
                12_000,
                Effect::Write(file, format!("{ENDPOINTS}{CONNECTED}")),
            );
        assert_eq!(
            watch(&platform, LogMark::default(), 2),
            WatchOutcome::Connected
        );
        assert_eq!(platform.slept_ms(), 12_000);
        assert!(platform.calls().is_empty());
    }

    #[test]
    fn reports_missing_server_data_during_a_rejoin() {
        let (platform, _) = repeated_restarts(2_000, 1);
        let platform = platform
            .after_ms(
                16_000,
                Effect::Write(log(SECOND_LOG), format!("{ENDPOINTS}{METADATA_FAILED}")),
            )
            .after_ms(21_000, Effect::Exit(game_dir()));
        let (outcome, events) = follow(&platform, &|| true);
        assert_eq!(outcome, WatchOutcome::ServerInfoFailed);
        assert_eq!(events.last(), Some(&SessionEvent::Starting));
        assert_eq!(
            actions(&platform),
            vec![format!("close:{}", game_dir()), GAME.to_string()]
        );
    }

    #[test]
    fn skips_a_pending_retry_when_fivem_is_connecting() {
        let (platform, _) = repeated_restarts(2_000, 1);
        let file = log(SECOND_LOG);
        let due = 16_000 + BUSY_RETRY_MS;
        let platform = platform
            .after_ms(16_000, Effect::Write(file.clone(), STARTING.to_string()))
            .after_ms(
                due,
                Effect::Write(file.clone(), format!("{STARTING}{VARIABLES}")),
            )
            .after_ms(
                due + 2_000,
                Effect::Write(file, format!("{STARTING}{VARIABLES}{CONNECTED}")),
            )
            .after_ms(due + 5_000, Effect::Exit(game_dir()));
        let (outcome, events) = follow(&platform, &|| true);
        assert_eq!(outcome, WatchOutcome::GameClosed);
        assert_eq!(events.last(), Some(&SessionEvent::Connected));
        assert_eq!(
            actions(&platform),
            vec![format!("close:{}", game_dir()), GAME.to_string()]
        );
    }

    #[test]
    fn times_out_without_connect_ok() {
        let platform = FakePlatform::new().file_with(&log(FIRST_LOG), ENDPOINTS);
        assert_eq!(
            watch(&platform, LogMark::default(), 2),
            WatchOutcome::TimedOut
        );
        assert!(platform.calls().is_empty());
    }

    #[test]
    fn skips_a_ticket_retry_when_another_attempt_has_started() {
        let platform = FakePlatform::new().file_with(
            &log(FIRST_LOG),
            &format!("{REJECTED}{VARIABLES}{CONNECTED}"),
        );
        assert_eq!(
            watch(&platform, LogMark::default(), 2),
            WatchOutcome::Connected
        );
        assert!(platform.calls().is_empty());
    }

    #[test]
    fn distinguishes_server_errors_from_other_rejections() {
        for (error, expected) in [
            (
                "Failed to fetch server variables. Details",
                WatchOutcome::ServerInfoFailed,
            ),
            (
                "Connection rejected by server: Server-Neustart",
                WatchOutcome::ServerStarting,
            ),
            (
                "Connection rejected by server:\nGrund: Server-Neustart",
                WatchOutcome::ServerStarting,
            ),
            (
                "Connection rejected by server: Other error\nOnConnectionError: The server is starting up.",
                WatchOutcome::OtherError,
            ),
            (
                "Connection rejected by server: Received connectOK",
                WatchOutcome::OtherError,
            ),
            (
                "Connection rejected by server: Other error",
                WatchOutcome::OtherError,
            ),
        ] {
            let platform = FakePlatform::new()
                .file_with(&log(FIRST_LOG), &format!("OnConnectionError: {error}\n"));
            assert_eq!(watch(&platform, LogMark::default(), 2), expected);
            assert!(platform.calls().is_empty());
        }
    }

    #[test]
    fn reports_a_starting_server_without_retrying_the_initial_join() {
        let file = log("CitizenFX_log_2026-11-28T173353.log");
        let platform = FakePlatform::new()
            .after_ms(1_000, Effect::Write(file, format!("{VARIABLES}{STARTING}")));
        assert_eq!(
            watch(&platform, LogMark::default(), 2),
            WatchOutcome::ServerStarting
        );
        assert!(platform.calls().is_empty());
    }

    #[test]
    fn gives_up_after_the_allowed_number_of_retries() {
        let file = log("CitizenFX_log_2026-11-28T173353.log");
        let platform = FakePlatform::new()
            .after_ms(1_000, Effect::Write(file.clone(), REJECTED.to_string()))
            .after_ms(2_000, Effect::Write(file.clone(), REJECTED.repeat(2)))
            .after_ms(3_000, Effect::Write(file, REJECTED.repeat(3)));
        assert_eq!(
            watch(&platform, LogMark::default(), 2),
            WatchOutcome::StillRejected
        );
        assert_eq!(platform.calls(), vec![GAME.to_string(), GAME.to_string()]);
    }

    #[test]
    fn ignores_what_a_running_fivem_logged_before_the_start() {
        let name = "CitizenFX_log_2026-11-28T173353.log";
        let file = log(name);
        let platform = FakePlatform::new().file_with(&file, REJECTED).after_ms(
            2_000,
            Effect::Write(file.clone(), format!("{REJECTED}{VARIABLES}{CONNECTED}")),
        );
        let before = mark(&platform, &dir());
        assert_eq!(before.length, REJECTED.len() as u64);
        assert_eq!(watch(&platform, before, 2), WatchOutcome::Connected);
        assert!(platform.calls().is_empty());
    }

    #[test]
    fn follows_a_log_file_created_by_the_new_session() {
        let old = log("CitizenFX_log_2026-11-27T235017.log");
        let new = log("CitizenFX_log_2026-11-28T173353.log");
        let platform = FakePlatform::new()
            .file_with(&old, &format!("{REJECTED}{CONNECTED}"))
            .after_ms(4_000, Effect::Write(new.clone(), REJECTED.to_string()))
            .after_ms(5_000, Effect::Write(new, format!("{REJECTED}{CONNECTED}")));
        let before = mark(&platform, &dir());
        assert_eq!(watch(&platform, before, 2), WatchOutcome::Connected);
        assert_eq!(platform.calls(), vec![GAME.to_string()]);
    }

    #[test]
    fn waits_for_the_line_to_be_written_completely() {
        let file = log("CitizenFX_log_2026-11-28T173353.log");
        let partial = REJECTED.trim_end_matches('\n').to_string();
        let platform = FakePlatform::new()
            .after_ms(1_000, Effect::Write(file.clone(), partial))
            .after_ms(2_000, Effect::Write(file.clone(), REJECTED.to_string()))
            .after_ms(3_000, Effect::Write(file, format!("{REJECTED}{CONNECTED}")));
        assert_eq!(
            watch(&platform, LogMark::default(), 2),
            WatchOutcome::Connected
        );
        assert_eq!(platform.calls(), vec![GAME.to_string()]);
    }

    #[test]
    fn stops_when_told_to_and_times_out_on_silence() {
        let config = Config::embedded();
        let settings = Settings::default();
        let platform = FakePlatform::new();
        let ctx = Context {
            platform: &platform,
            config: &config,
            settings: &settings,
        };
        let options = WatchOptions {
            max_retries: 2,
            ..WatchOptions::default()
        };
        assert_eq!(
            super::watch(
                &ctx,
                &dir(),
                LogMark::default(),
                &options,
                &|| false,
                &mut |_| {}
            ),
            WatchOutcome::Stopped
        );
        assert_eq!(
            watch(&platform, LogMark::default(), 2),
            WatchOutcome::TimedOut
        );
        assert_eq!(platform.slept_ms(), TIMEOUT_MS);
        let refreshes = platform
            .calls()
            .iter()
            .filter(|call| call.starts_with("http:POST /client"))
            .count() as u64;
        assert_eq!(refreshes, TIMEOUT_MS / REFRESH_MS);
    }

    #[test]
    fn keeps_the_server_prepared_until_fivem_starts_connecting() {
        let file = log("CitizenFX_log_2026-11-28T173353.log");
        let platform = FakePlatform::new()
            .after_ms(150_000, Effect::Write(file.clone(), VARIABLES.to_string()))
            .after_ms(
                260_000,
                Effect::Write(file, format!("{VARIABLES}{CONNECTED}")),
            );
        assert_eq!(
            watch(&platform, LogMark::default(), 2),
            WatchOutcome::Connected
        );
        let posts = platform
            .calls()
            .iter()
            .filter(|call| call.starts_with("http:POST /client"))
            .count();
        assert_eq!(posts, 1);
        assert!(platform
            .calls()
            .iter()
            .all(|call| !call.starts_with("shell:")));
    }

    #[test]
    fn reports_when_the_link_cannot_be_sent_again() {
        let file = log("CitizenFX_log_2026-11-28T173353.log");
        let platform = FakePlatform::new()
            .failing_shell("fivem://connect/gig.gvmp.de")
            .after_ms(1_000, Effect::Write(file, REJECTED.to_string()));
        assert_eq!(
            watch(&platform, LogMark::default(), 2),
            WatchOutcome::StartFailed
        );
    }

    #[test]
    fn leaves_unknown_rejections_alone() {
        let platform = FakePlatform::new().after_ms(
            1_000,
            Effect::Write(log(FIRST_LOG), format!("{VARIABLES}{UNKNOWN}")),
        );
        assert_eq!(
            watch(&platform, LogMark::default(), 2),
            WatchOutcome::OtherError
        );
        assert!(platform.calls().is_empty());
    }

    #[test]
    fn reports_a_connection_refused_for_missing_discord() {
        let platform = FakePlatform::new().after_ms(
            1_000,
            Effect::Write(log(FIRST_LOG), format!("{VARIABLES}{DISCORD}")),
        );
        assert_eq!(
            watch(&platform, LogMark::default(), 2),
            WatchOutcome::DiscordMissing
        );
        assert!(platform.calls().is_empty());
    }

    #[test]
    fn does_not_restart_fivem_for_an_unregistered_gvmp_account() {
        let rejection = "OnConnectionError: Connection rejected by server: Für dich gibt es bei uns noch keinen Zugang.\nRegistriere dich auf gvmp.de und verknüpfe dort deinen Discord-Account.\n";
        let platform = FakePlatform::new().file_with(&log(FIRST_LOG), rejection);
        assert_eq!(
            watch(&platform, LogMark::default(), 2),
            WatchOutcome::OtherError
        );
        assert!(platform.calls().is_empty());
    }

    #[test]
    fn reads_only_what_was_appended_since_the_last_look() {
        let file = log(FIRST_LOG);
        let platform = FakePlatform::new().file_with(&file, "one\ntwo\npart");
        let folder = dir();
        let mut reader = LogReader::new(&platform, &folder, LogMark::default());
        assert_eq!(reader.fresh_lines(), vec!["one", "two"]);
        assert!(reader.fresh_lines().is_empty());
        let platform = platform.file_with(&file, "one\ntwo\npartial ü\nnext");
        let mut reader = LogReader::new(
            &platform,
            &folder,
            LogMark {
                name: Some(FIRST_LOG.to_string()),
                length: 8,
            },
        );
        assert_eq!(reader.fresh_lines(), vec!["partial ü"]);
        reader.skip_to_end();
        assert!(reader.fresh_lines().is_empty());
    }

    #[test]
    fn a_failed_settings_check_prevents_a_rejoin() {
        let session = format!("{VARIABLES}{CONNECTED}");
        let platform = playing()
            .settings_unavailable()
            .after_ms(2_000, Effect::Write(log(FIRST_LOG), session.clone()))
            .after_ms(
                6_000,
                Effect::Write(log(FIRST_LOG), format!("{session}{RESTART_KICK}")),
            );
        assert_eq!(follow(&platform, &|| true).0, WatchOutcome::StartFailed);
        assert!(!actions(&platform).iter().any(|call| call == GAME));
    }

    #[test]
    fn closes_fivem_and_reconnects_after_a_server_restart() {
        let first = log(FIRST_LOG);
        let session = format!("{VARIABLES}{CONNECTED}");
        let platform = playing()
            .info_response("{}")
            .info_response(r#"{"vars":{"sv_enforceGameBuild":"3788","sv_defaultGameBuild":"3889","sv_pureLevel":"2","sv_poolSizesIncrease":{"TxdStore":4000}}}"#)
            .after_ms(2_000, Effect::Write(first.clone(), session.clone()))
            .after_ms(
                6_000,
                Effect::Write(first, format!("{session}{RESTART_KICK}")),
            )
            .after_ms(6_000, Effect::Http(None))
            .after_ms(40_000, Effect::Http(Some(200)))
            .after_ms(
                45_000,
                Effect::Write(log(SECOND_LOG), CONNECTED.to_string()),
            )
            .after_ms(50_000, Effect::Exit(game_dir()));
        let (outcome, events) = follow(&platform, &|| true);
        assert_eq!(outcome, WatchOutcome::GameClosed);
        let applied = platform.game_settings(&game_dir()).unwrap();
        assert_eq!(applied["SavedBuildNumber"], "3788");
        assert_eq!(applied["PureLevel"], "2");
        assert_eq!(applied["PoolSizesIncrease"], r#"{"TxdStore":4000}"#);
        assert_eq!(
            events,
            vec![
                SessionEvent::Connected,
                lost(LossReason::Restart),
                SessionEvent::Closing,
                SessionEvent::WaitingForServer,
                SessionEvent::Starting,
                SessionEvent::Connected,
            ]
        );
        assert_eq!(
            actions(&platform),
            vec![format!("close:{}", game_dir()), GAME.to_string()]
        );
        let probes = platform
            .calls()
            .iter()
            .filter(|call| call.starts_with("http:GET /info.json"))
            .count();
        assert_eq!(probes, 6 + 2);
        assert_eq!(platform.slept_ms(), 50_000);
    }

    #[test]
    fn reads_disconnects_in_the_same_batch_as_connect_ok() {
        let file = log(FIRST_LOG);
        let platform = playing().file_with(&file, &format!("{CONNECTED}{SHUTDOWN}"));
        let (outcome, events) = follow(&platform, &|| platform.slept_ms() < 3_000);
        assert_eq!(outcome, WatchOutcome::Stopped);
        assert_eq!(
            events,
            vec![SessionEvent::Connected, lost(LossReason::Restart)]
        );
        assert!(actions(&platform).is_empty());

        let platform = playing().file_with(&file, &format!("{CONNECTED}{ADMIN_KICK}"));
        let (outcome, events) = follow(&platform, &|| platform.slept_ms() < 3_000);
        assert_eq!(outcome, WatchOutcome::Kicked);
        assert_eq!(events, vec![SessionEvent::Connected]);
        assert!(actions(&platform).is_empty());
    }

    #[test]
    fn recognises_a_shutdown_and_a_lost_connection() {
        for (lines, reason) in [
            (SHUTDOWN, LossReason::Restart),
            (TIMED_OUT, LossReason::ConnectionLost),
        ] {
            let file = log(FIRST_LOG);
            let platform = playing()
                .after_ms(1_000, Effect::Write(file.clone(), CONNECTED.to_string()))
                .after_ms(3_000, Effect::Write(file, format!("{CONNECTED}{lines}")))
                .after_ms(20_000, Effect::Exit(game_dir()));
            let (outcome, events) = follow(&platform, &|| true);
            assert_eq!(outcome, WatchOutcome::GameClosed);
            assert_eq!(
                events,
                vec![
                    SessionEvent::Connected,
                    lost(reason),
                    SessionEvent::Closing,
                    SessionEvent::WaitingForServer,
                    SessionEvent::Starting,
                ]
            );
            assert_eq!(platform.slept_ms(), 13_000 + START_GRACE_MS);
        }
    }

    #[test]
    fn does_nothing_after_a_kick_for_another_reason() {
        let file = log(FIRST_LOG);
        let platform = playing()
            .after_ms(1_000, Effect::Write(file.clone(), CONNECTED.to_string()))
            .after_ms(
                3_000,
                Effect::Write(file, format!("{CONNECTED}{ADMIN_KICK}")),
            );
        let (outcome, events) = follow(&platform, &|| true);
        assert_eq!(outcome, WatchOutcome::Kicked);
        assert_eq!(events, vec![SessionEvent::Connected]);
        assert!(platform.calls().is_empty());
    }

    #[test]
    fn ends_quietly_when_the_player_closes_fivem() {
        let platform = playing()
            .after_ms(1_000, Effect::Write(log(FIRST_LOG), CONNECTED.to_string()))
            .after_ms(9_000, Effect::Exit(game_dir()));
        let (outcome, events) = follow(&platform, &|| true);
        assert_eq!(outcome, WatchOutcome::GameClosed);
        assert_eq!(events, vec![SessionEvent::Connected]);
        assert!(platform.calls().is_empty());
        assert_eq!(platform.slept_ms(), 11_000);
    }

    #[test]
    fn leaves_fivem_alone_when_the_player_cancels_the_countdown() {
        let file = log(FIRST_LOG);
        let platform = playing()
            .after_ms(1_000, Effect::Write(file.clone(), CONNECTED.to_string()))
            .after_ms(3_000, Effect::Write(file, format!("{CONNECTED}{SHUTDOWN}")));
        let (outcome, events) = follow(&platform, &|| platform.slept_ms() < 8_000);
        assert_eq!(outcome, WatchOutcome::Stopped);
        assert_eq!(
            events,
            vec![SessionEvent::Connected, lost(LossReason::Restart)]
        );
        assert!(platform.calls().is_empty());
        assert_eq!(platform.processes_in(&game_dir()), 1);
    }

    #[test]
    fn cancelling_while_waiting_for_a_window_to_close_prevents_force_quit() {
        let (platform, _) = repeated_restarts(2_000, 1);
        let platform = platform.ignores_close();
        let (outcome, _) = follow(&platform, &|| platform.slept_ms() < 15_000);
        assert_eq!(outcome, WatchOutcome::Stopped);
        assert_eq!(actions(&platform), vec![format!("close:{}", game_dir())]);
        assert_eq!(platform.processes_in(&game_dir()), 1);
    }

    #[test]
    fn cancelling_during_any_preconnect_request_prevents_launch() {
        for cancel_after in 2..=7 {
            let (platform, _) = repeated_restarts(2_000, 1);
            let platform = platform.slow_http();
            let requests = || {
                platform
                    .calls()
                    .iter()
                    .filter(|s| s.starts_with("http:"))
                    .count()
            };
            let (outcome, events) = follow(&platform, &|| requests() < cancel_after);
            assert_eq!(outcome, WatchOutcome::Stopped);
            assert_eq!(events.last(), Some(&SessionEvent::Starting));
            assert_eq!(requests(), cancel_after);
            assert_eq!(actions(&platform), vec![format!("close:{}", game_dir())]);
        }
    }

    #[test]
    fn cancelling_on_the_last_poll_prevents_ticket_and_busy_retries() {
        for (error, delay) in [(REJECTED, 0), (STARTING, BUSY_RETRY_MS)] {
            let (platform, _) = repeated_restarts(2_000, 1);
            let platform =
                platform.after_ms(16_000, Effect::Write(log(SECOND_LOG), error.to_string()));
            let (outcome, _) = follow(&platform, &|| platform.slept_ms() < 16_000 + delay);
            assert_eq!(outcome, WatchOutcome::Stopped);
            assert_eq!(
                actions(&platform),
                vec![format!("close:{}", game_dir()), GAME.to_string()]
            );
        }
    }

    #[test]
    fn ends_fivem_by_force_when_it_ignores_the_close_request() {
        let file = log(FIRST_LOG);
        let platform = playing()
            .ignores_close()
            .after_ms(1_000, Effect::Write(file.clone(), CONNECTED.to_string()))
            .after_ms(3_000, Effect::Write(file, format!("{CONNECTED}{SHUTDOWN}")));
        let (outcome, _) = follow(&platform, &|| platform.slept_ms() < 40_000);
        assert_eq!(outcome, WatchOutcome::Stopped);
        assert_eq!(
            actions(&platform),
            vec![
                format!("close:{}", game_dir()),
                format!("terminate:{}", game_dir()),
                GAME.to_string()
            ]
        );
    }

    #[test]
    fn asks_the_player_when_fivem_cannot_be_closed() {
        let file = log(FIRST_LOG);
        let platform = playing()
            .ignores_close()
            .survives_terminate()
            .after_ms(1_000, Effect::Write(file.clone(), CONNECTED.to_string()))
            .after_ms(3_000, Effect::Write(file, format!("{CONNECTED}{SHUTDOWN}")));
        let (outcome, events) = follow(&platform, &|| true);
        assert_eq!(outcome, WatchOutcome::CloseBlocked);
        assert_eq!(events.last(), Some(&SessionEvent::CloseBlocked));
        assert!(platform.calls().iter().all(|call| call != GAME));
        assert_eq!(
            platform.slept_ms(),
            13_000 + CLOSE_WAIT_MS + TERMINATE_WAIT_MS + CLOSE_BLOCKED_WAIT_MS
        );
    }

    #[test]
    fn gives_up_when_the_server_stays_away() {
        let file = log(FIRST_LOG);
        let platform = playing()
            .after_ms(1_000, Effect::Write(file.clone(), CONNECTED.to_string()))
            .after_ms(3_000, Effect::Write(file, format!("{CONNECTED}{SHUTDOWN}")))
            .after_ms(3_000, Effect::Http(Some(503)));
        let (outcome, events) = follow(&platform, &|| true);
        assert_eq!(outcome, WatchOutcome::ServerUnreachable);
        assert_eq!(events.last(), Some(&SessionEvent::WaitingForServer));
        assert!(platform.calls().iter().all(|call| call != GAME));
        assert_eq!(platform.slept_ms(), 13_000 + SERVER_WAIT_MS);
    }

    #[test]
    fn keeps_trying_while_the_restarted_server_is_still_starting() {
        let first = log(FIRST_LOG);
        let second = log(SECOND_LOG);
        let platform = playing()
            .after_ms(1_000, Effect::Write(first.clone(), CONNECTED.to_string()))
            .after_ms(
                3_000,
                Effect::Write(first, format!("{CONNECTED}{SHUTDOWN}")),
            )
            .after_ms(16_000, Effect::Write(second.clone(), STARTING.to_string()))
            .after_ms(
                35_000,
                Effect::Write(second, format!("{STARTING}{CONNECTED}")),
            )
            .after_ms(38_000, Effect::Exit(game_dir()));
        let (outcome, events) = follow(&platform, &|| true);
        assert_eq!(outcome, WatchOutcome::GameClosed);
        assert_eq!(
            events[events.len() - 2..],
            [SessionEvent::Starting, SessionEvent::Connected]
        );
        assert_eq!(
            actions(&platform),
            vec![
                format!("close:{}", game_dir()),
                GAME.to_string(),
                GAME.to_string()
            ]
        );
        assert_eq!(platform.slept_ms(), 40_000);
    }

    fn repeated_restarts(session_ms: u64, count: u64) -> (FakePlatform, u64) {
        let file = log(FIRST_LOG);
        let mut platform = playing();
        let mut content = String::new();
        let mut start = 0;
        for _ in 0..count {
            content.push_str(CONNECTED);
            platform =
                platform.after_ms(start + 1_000, Effect::Write(file.clone(), content.clone()));
            content.push_str(SHUTDOWN);
            let lost_at = start + 1_000 + session_ms;
            platform = platform.after_ms(lost_at, Effect::Write(file.clone(), content.clone()));
            start = lost_at + u64::from(COUNTDOWN_SECONDS) * 1000;
        }
        (platform, start)
    }

    #[test]
    fn stops_reconnecting_when_sessions_keep_ending_right_away() {
        let (platform, _) = repeated_restarts(2_000, 8);
        let (outcome, _) = follow(&platform, &|| true);
        assert_eq!(outcome, WatchOutcome::GaveUp);
        let starts = platform.calls().iter().filter(|call| *call == GAME).count();
        assert_eq!(starts, MAX_QUICK_REJOINS as usize);
    }

    #[test]
    fn keeps_reconnecting_across_restarts_of_long_sessions() {
        let (platform, end) = repeated_restarts(STABLE_SESSION_MS, 8);
        let platform = platform.after_ms(end + 1_000, Effect::Exit(game_dir()));
        let (outcome, _) = follow(&platform, &|| true);
        assert_eq!(outcome, WatchOutcome::GameClosed);
        let starts = platform.calls().iter().filter(|call| *call == GAME).count();
        assert_eq!(starts, 8);
    }

    #[test]
    fn closes_the_game_on_request() {
        let platform = playing();
        assert!(close_game(&platform, &game_dir()));
        assert_eq!(platform.calls(), vec![format!("close:{}", game_dir())]);
        assert!(close_game(&FakePlatform::new(), &game_dir()));
        let stuck = playing().ignores_close().survives_terminate();
        assert!(!close_game(&stuck, &game_dir()));
    }

    #[test]
    fn closes_only_fivem_even_when_it_shares_a_shallow_install_folder() {
        let dir = r"D:\FiveM";
        let platform = FakePlatform::new()
            .process(r"D:\FiveM\FiveM.exe")
            .process(r"D:\FiveM\FiveM.app\data\cache\subprocess\FiveM_b3889_GTAProcess.exe")
            .process(r"D:\FiveM\editor.exe")
            .process(r"D:\FiveM\tools\FiveM_Helper.exe")
            .process(r"D:\Other\FiveM.exe")
            .ignores_close();
        assert_eq!(platform.processes_in(dir), 2);
        assert!(close_game(&platform, dir));
        assert_eq!(platform.processes_in(dir), 0);
        assert!(platform.process_running("editor.exe"));
        assert!(platform.process_running("FiveM_Helper.exe"));
        assert_eq!(platform.processes_in(r"D:\Other"), 1);
        assert_eq!(
            actions(&platform),
            vec![format!("close:{dir}"), format!("terminate:{dir}")]
        );
    }
}
