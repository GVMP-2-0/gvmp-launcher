use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde::Serialize;

use crate::config::{Config, InstallerConfig};
use crate::detect::Detection;
use crate::model::ComponentId;
use crate::platform::{Platform, PlatformError};
use crate::winpath;

const WEBVIEW_RUNTIME_ARGUMENT: &str = "/install";

#[derive(Debug, Clone, Default)]
pub struct CancelFlag(Arc<AtomicBool>);

impl CancelFlag {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Preparing,
    Downloading,
    Verifying,
    Installing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Progress {
    pub id: ComponentId,
    pub phase: Phase,
    pub received: u64,
    pub total: Option<u64>,
}

impl Progress {
    fn phase(id: ComponentId, phase: Phase) -> Self {
        Self {
            id,
            phase,
            received: 0,
            total: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportError {
    Cancelled,
    HostNotAllowed,
    Failed(String),
}

pub trait Transport: Send + Sync {
    fn manifest(&self, url: &str, cancel: &CancelFlag) -> Result<Vec<u8>, TransportError>;

    fn download(
        &self,
        url: &str,
        dest: &str,
        cancel: &CancelFlag,
        on_progress: &mut dyn FnMut(u64, Option<u64>),
    ) -> Result<(), TransportError>;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "code", content = "detail", rename_all = "snake_case")]
pub enum InstallError {
    NotInstallable,
    Cancelled,
    HostNotAllowed,
    DownloadFailed(String),
    SignatureInvalid,
    PublisherMismatch(String),
    ChecksumMismatch,
    VersionLookupFailed,
    TeamspeakMissing,
    PackageInstallerMissing,
    InstallerCancelled,
    InstallerFailed(String),
}

impl From<TransportError> for InstallError {
    fn from(error: TransportError) -> Self {
        match error {
            TransportError::Cancelled => InstallError::Cancelled,
            TransportError::HostNotAllowed => InstallError::HostNotAllowed,
            TransportError::Failed(message) => InstallError::DownloadFailed(message),
        }
    }
}

pub struct InstallContext<'a> {
    pub platform: &'a dyn Platform,
    pub config: &'a Config,
    pub transport: &'a dyn Transport,
    pub download_dir: &'a str,
}

pub fn install(
    ctx: &InstallContext<'_>,
    detection: &Detection,
    id: ComponentId,
    cancel: &CancelFlag,
    on_progress: &mut dyn FnMut(Progress),
) -> Result<(), InstallError> {
    match id {
        ComponentId::Gta => Err(InstallError::NotInstallable),
        ComponentId::Fivem => install_signed(
            ctx,
            id,
            &ctx.config.fivem,
            Launch::FromShell,
            cancel,
            on_progress,
        ),
        ComponentId::Teamspeak => install_signed(
            ctx,
            id,
            &ctx.config.teamspeak_client,
            Launch::Wait,
            cancel,
            on_progress,
        ),
        ComponentId::Discord => install_signed(
            ctx,
            id,
            &ctx.config.discord,
            Launch::Wait,
            cancel,
            on_progress,
        ),
        ComponentId::VoicePlugin => install_voice_plugin(ctx, detection, cancel, on_progress),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Launch {
    Wait,
    FromShell,
}

fn install_signed(
    ctx: &InstallContext<'_>,
    id: ComponentId,
    installer: &InstallerConfig,
    launch: Launch,
    cancel: &CancelFlag,
    on_progress: &mut dyn FnMut(Progress),
) -> Result<(), InstallError> {
    on_progress(Progress::phase(id, Phase::Preparing));
    let file = download(
        ctx,
        id,
        &installer.url,
        &installer.file_name,
        cancel,
        on_progress,
    )?;
    on_progress(Progress::phase(id, Phase::Verifying));
    if let Err(error) = verify_publisher(ctx.platform, &file, &installer.publishers) {
        ctx.platform.remove_file(&file);
        return Err(error);
    }
    if launch == Launch::FromShell {
        on_progress(Progress::phase(id, Phase::Installing));
        if ctx.platform.open_from_shell(&file).is_ok() {
            return Ok(());
        }
    }
    let result = run(ctx, id, &file, &[], on_progress);
    ctx.platform.remove_file(&file);
    result
}

fn install_voice_plugin(
    ctx: &InstallContext<'_>,
    detection: &Detection,
    cancel: &CancelFlag,
    on_progress: &mut dyn FnMut(Progress),
) -> Result<(), InstallError> {
    let id = ComponentId::VoicePlugin;
    let plugin = &ctx.config.voice_plugin;
    if !detection.voice.teamspeak_found {
        return Err(InstallError::TeamspeakMissing);
    }
    if detection.voice.dll.is_some() && detection.voice.update_reason.is_none() {
        return Err(InstallError::NotInstallable);
    }
    let installer = detection
        .voice
        .package_installer
        .as_deref()
        .ok_or(InstallError::PackageInstallerMissing)?;
    on_progress(Progress::phase(id, Phase::Preparing));
    let version = plugin.target();
    if !version.is_valid() {
        return Err(InstallError::VersionLookupFailed);
    }
    if !ctx.config.is_url_allowed(&plugin.version_url) {
        return Err(InstallError::HostNotAllowed);
    }
    if cancel.is_cancelled() {
        return Err(InstallError::Cancelled);
    }
    let manifest = ctx.transport.manifest(&plugin.version_url, cancel)?;
    if !plugin.matches_manifest(&manifest) {
        return Err(InstallError::VersionLookupFailed);
    }
    let url = plugin.package_url.replace("{version}", &version.version);
    let file_name = plugin.file_name.replace("{version}", &version.version);
    let file = download(ctx, id, &url, &file_name, cancel, on_progress)?;
    on_progress(Progress::phase(id, Phase::Verifying));
    let result = verify_checksum(ctx.platform, &file, &version.sha256).and_then(|()| {
        if cancel.is_cancelled() {
            return Err(InstallError::Cancelled);
        }
        run(ctx, id, installer, std::slice::from_ref(&file), on_progress)
    });
    ctx.platform.remove_file(&file);
    result
}

fn download(
    ctx: &InstallContext<'_>,
    id: ComponentId,
    url: &str,
    file_name: &str,
    cancel: &CancelFlag,
    on_progress: &mut dyn FnMut(Progress),
) -> Result<String, InstallError> {
    fetch(ctx, url, file_name, cancel, &mut |received, total| {
        on_progress(Progress {
            id,
            phase: Phase::Downloading,
            received,
            total,
        })
    })
}

fn fetch(
    ctx: &InstallContext<'_>,
    url: &str,
    file_name: &str,
    cancel: &CancelFlag,
    report: &mut dyn FnMut(u64, Option<u64>),
) -> Result<String, InstallError> {
    if !ctx.config.is_url_allowed(url) {
        return Err(InstallError::HostNotAllowed);
    }
    if cancel.is_cancelled() {
        return Err(InstallError::Cancelled);
    }
    if !ctx.platform.create_dir_all(ctx.download_dir) {
        return Err(InstallError::DownloadFailed(
            "download directory".to_string(),
        ));
    }
    let dest = winpath::join(ctx.download_dir, file_name);
    report(0, None);
    let outcome = ctx.transport.download(url, &dest, cancel, report);
    let outcome = match outcome {
        Ok(()) if cancel.is_cancelled() => Err(TransportError::Cancelled),
        other => other,
    };
    match outcome {
        Ok(()) => Ok(dest),
        Err(error) => {
            ctx.platform.remove_file(&dest);
            Err(error.into())
        }
    }
}

fn verify_publisher(
    platform: &dyn Platform,
    file: &str,
    publishers: &[String],
) -> Result<(), InstallError> {
    let signature = platform.verify_signature(file);
    if !signature.trusted {
        return Err(InstallError::SignatureInvalid);
    }
    let publisher = signature.publisher.unwrap_or_default();
    let known = publishers
        .iter()
        .any(|allowed| allowed.trim().eq_ignore_ascii_case(publisher.trim()));
    if known {
        Ok(())
    } else {
        Err(InstallError::PublisherMismatch(publisher))
    }
}

fn verify_checksum(
    platform: &dyn Platform,
    file: &str,
    expected: &str,
) -> Result<(), InstallError> {
    match platform.sha256_file(file) {
        Some(actual) if actual.eq_ignore_ascii_case(expected) => Ok(()),
        _ => Err(InstallError::ChecksumMismatch),
    }
}

fn run(
    ctx: &InstallContext<'_>,
    id: ComponentId,
    exe: &str,
    args: &[String],
    on_progress: &mut dyn FnMut(Progress),
) -> Result<(), InstallError> {
    on_progress(Progress::phase(id, Phase::Installing));
    run_installer(ctx.platform, exe, args)
}

fn run_installer(platform: &dyn Platform, exe: &str, args: &[String]) -> Result<(), InstallError> {
    match platform.run_and_wait(exe, args) {
        Ok(0 | 1641 | 3010) => Ok(()),
        Ok(1602 | 1223) | Err(PlatformError::Cancelled) => Err(InstallError::InstallerCancelled),
        Ok(code) => Err(InstallError::InstallerFailed(format!("Exit code {code}"))),
        Err(PlatformError::Failed(message)) => Err(InstallError::InstallerFailed(message)),
    }
}

pub fn install_webview_runtime(ctx: &InstallContext<'_>) -> Result<(), InstallError> {
    let installer = &ctx.config.webview_runtime;
    let file = fetch(
        ctx,
        &installer.url,
        &installer.file_name,
        &CancelFlag::default(),
        &mut |_, _| {},
    )?;
    let arguments = [WEBVIEW_RUNTIME_ARGUMENT.to_string()];
    let result = verify_publisher(ctx.platform, &file, &installer.publishers)
        .and_then(|()| run_installer(ctx.platform, &file, &arguments));
    ctx.platform.remove_file(&file);
    result
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use super::*;
    use crate::detect::{self, fixtures};
    use crate::model::Settings;
    use crate::platform::fake::FakePlatform;

    const DOWNLOADS: &str = "C:\\Users\\Test\\AppData\\Local\\de.gvmp.launcher\\downloads";

    #[derive(Default)]
    struct FakeTransport {
        manifest: Option<&'static str>,
        failures: HashMap<String, TransportError>,
        cancel_during_download: bool,
        requests: Mutex<Vec<String>>,
    }

    impl Transport for FakeTransport {
        fn manifest(&self, url: &str, _cancel: &CancelFlag) -> Result<Vec<u8>, TransportError> {
            self.requests
                .lock()
                .unwrap()
                .push(format!("manifest:{url}"));
            if let Some(error) = self.failures.get(url) {
                return Err(error.clone());
            }
            Ok(self
                .manifest
                .unwrap_or(r#"{"currentVersion":"1.3.0","currentBetaVersion":"1.3.0"}"#)
                .as_bytes()
                .to_vec())
        }

        fn download(
            &self,
            url: &str,
            dest: &str,
            cancel: &CancelFlag,
            on_progress: &mut dyn FnMut(u64, Option<u64>),
        ) -> Result<(), TransportError> {
            self.requests
                .lock()
                .unwrap()
                .push(format!("download:{url}->{dest}"));
            if let Some(error) = self.failures.get(url) {
                return Err(error.clone());
            }
            on_progress(50, Some(100));
            if self.cancel_during_download {
                cancel.cancel();
                return Ok(());
            }
            on_progress(100, Some(100));
            Ok(())
        }
    }

    fn execute(
        platform: &FakePlatform,
        transport: &FakeTransport,
        id: ComponentId,
    ) -> (Result<(), InstallError>, Vec<Progress>) {
        execute_with(&Config::embedded(), platform, transport, id)
    }

    fn execute_with(
        config: &Config,
        platform: &FakePlatform,
        transport: &FakeTransport,
        id: ComponentId,
    ) -> (Result<(), InstallError>, Vec<Progress>) {
        let settings = Settings::default();
        let detection = detect::detect(&detect::Context {
            platform,
            config,
            settings: &settings,
        });
        let ctx = InstallContext {
            platform,
            config,
            transport,
            download_dir: DOWNLOADS,
        };
        let mut events = Vec::new();
        let result = install(
            &ctx,
            &detection,
            id,
            &CancelFlag::default(),
            &mut |progress| events.push(progress),
        );
        (result, events)
    }

    fn phases(events: &[Progress]) -> Vec<Phase> {
        let mut phases: Vec<Phase> = events.iter().map(|event| event.phase).collect();
        phases.dedup();
        phases
    }

    #[test]
    fn interprets_success_restart_cancel_and_failure_exit_codes() {
        let run = |code| {
            let platform = FakePlatform::new().run_result("setup.exe", Ok(code));
            run_installer(&platform, "setup.exe", &[])
        };
        for code in [0, 1641, 3010] {
            assert_eq!(run(code), Ok(()));
        }
        for code in [1602, 1223] {
            assert_eq!(run(code), Err(InstallError::InstallerCancelled));
        }
        assert_eq!(
            run(1603),
            Err(InstallError::InstallerFailed("Exit code 1603".into()))
        );
    }

    #[test]
    fn installs_signed_installer_and_cleans_up() {
        let file = format!("{DOWNLOADS}\\TeamSpeak3-Client-win64-3.6.2.exe");
        let platform = FakePlatform::new().signature(&file, true, Some("TeamSpeak Systems GmbH"));
        let transport = FakeTransport::default();
        let (result, events) = execute(&platform, &transport, ComponentId::Teamspeak);
        assert_eq!(result, Ok(()));
        assert_eq!(
            phases(&events),
            vec![
                Phase::Preparing,
                Phase::Downloading,
                Phase::Verifying,
                Phase::Installing
            ]
        );
        assert_eq!(
            platform.calls(),
            vec![format!("run:{file} "), format!("remove:{file}")]
        );
    }

    #[test]
    fn refuses_unsigned_installer_without_running_it() {
        let platform = FakePlatform::new();
        let (result, _) = execute(&platform, &FakeTransport::default(), ComponentId::Discord);
        assert_eq!(result, Err(InstallError::SignatureInvalid));
        assert!(platform
            .calls()
            .iter()
            .all(|call| !call.starts_with("run:")));
    }

    #[test]
    fn refuses_installer_from_unexpected_publisher() {
        let file = format!("{DOWNLOADS}\\FiveM.exe");
        let platform = FakePlatform::new().signature(&file, true, Some("Someone Else Ltd."));
        let (result, _) = execute(&platform, &FakeTransport::default(), ComponentId::Fivem);
        assert_eq!(
            result,
            Err(InstallError::PublisherMismatch(
                "Someone Else Ltd.".to_string()
            ))
        );
        assert!(platform
            .calls()
            .iter()
            .all(|call| !call.starts_with("run:") && !call.starts_with("shell:")));
    }

    #[test]
    fn starts_fivem_setup_through_the_shell_and_keeps_the_file() {
        let file = format!("{DOWNLOADS}\\FiveM.exe");
        let platform = FakePlatform::new().signature(&file, true, Some("Rockstar Games, Inc."));
        let (result, events) = execute(&platform, &FakeTransport::default(), ComponentId::Fivem);
        assert_eq!(result, Ok(()));
        assert_eq!(
            events.last().map(|event| event.phase),
            Some(Phase::Installing)
        );
        assert_eq!(platform.calls(), vec![format!("shell:{file}")]);
    }

    #[test]
    fn falls_back_to_a_direct_start_when_the_shell_refuses() {
        let file = format!("{DOWNLOADS}\\FiveM.exe");
        let platform = FakePlatform::new()
            .signature(&file, true, Some("Rockstar Games, Inc."))
            .failing_shell(&file);
        let (result, _) = execute(&platform, &FakeTransport::default(), ComponentId::Fivem);
        assert_eq!(result, Ok(()));
        assert_eq!(
            platform.calls(),
            vec![
                format!("shell-failed:{file}"),
                format!("run:{file} "),
                format!("remove:{file}"),
            ]
        );
    }

    #[test]
    fn reports_cancelled_download_and_removes_partial_file() {
        let file = format!("{DOWNLOADS}\\DiscordSetup.exe");
        let platform = FakePlatform::new().signature(&file, true, Some("Discord Inc."));
        let transport = FakeTransport {
            cancel_during_download: true,
            ..FakeTransport::default()
        };
        let (result, _) = execute(&platform, &transport, ComponentId::Discord);
        assert_eq!(result, Err(InstallError::Cancelled));
        assert_eq!(platform.calls(), vec![format!("remove:{file}")]);
    }

    #[test]
    fn maps_declined_elevation_to_installer_cancelled() {
        let file = format!("{DOWNLOADS}\\TeamSpeak3-Client-win64-3.6.2.exe");
        let platform = FakePlatform::new()
            .signature(&file, true, Some("TeamSpeak Systems GmbH"))
            .run_result(
                "TeamSpeak3-Client-win64-3.6.2.exe",
                Err(PlatformError::Cancelled),
            );
        let (result, _) = execute(&platform, &FakeTransport::default(), ComponentId::Teamspeak);
        assert_eq!(result, Err(InstallError::InstallerCancelled));
    }

    fn runtime_context<'a>(
        platform: &'a FakePlatform,
        transport: &'a FakeTransport,
        config: &'a Config,
    ) -> InstallContext<'a> {
        InstallContext {
            platform,
            config,
            transport,
            download_dir: DOWNLOADS,
        }
    }

    #[test]
    fn installs_the_webview_runtime_from_microsoft_and_cleans_up() {
        let config = Config::embedded();
        let file = format!("{DOWNLOADS}\\MicrosoftEdgeWebview2Setup.exe");
        let platform = FakePlatform::new().signature(&file, true, Some("Microsoft Corporation"));
        let transport = FakeTransport::default();
        let result = install_webview_runtime(&runtime_context(&platform, &transport, &config));
        assert_eq!(result, Ok(()));
        assert_eq!(
            transport.requests.lock().unwrap().as_slice(),
            [format!("download:{}->{file}", config.webview_runtime.url)]
        );
        assert_eq!(
            platform.calls(),
            vec![format!("run:{file} /install"), format!("remove:{file}")]
        );
    }

    #[test]
    fn refuses_a_webview_runtime_that_microsoft_did_not_sign() {
        let config = Config::embedded();
        let file = format!("{DOWNLOADS}\\MicrosoftEdgeWebview2Setup.exe");
        let transport = FakeTransport::default();

        let unsigned = FakePlatform::new();
        assert_eq!(
            install_webview_runtime(&runtime_context(&unsigned, &transport, &config)),
            Err(InstallError::SignatureInvalid)
        );
        assert_eq!(unsigned.calls(), vec![format!("remove:{file}")]);

        let foreign = FakePlatform::new().signature(&file, true, Some("Someone Else Ltd."));
        assert_eq!(
            install_webview_runtime(&runtime_context(&foreign, &transport, &config)),
            Err(InstallError::PublisherMismatch(
                "Someone Else Ltd.".to_string()
            ))
        );
        assert_eq!(foreign.calls(), vec![format!("remove:{file}")]);
    }

    #[test]
    fn reports_a_failed_webview_runtime_download_without_running_anything() {
        let config = Config::embedded();
        let file = format!("{DOWNLOADS}\\MicrosoftEdgeWebview2Setup.exe");
        let platform = FakePlatform::new();
        let transport = FakeTransport {
            failures: HashMap::from([(
                config.webview_runtime.url.clone(),
                TransportError::Failed("offline".to_string()),
            )]),
            ..FakeTransport::default()
        };
        assert_eq!(
            install_webview_runtime(&runtime_context(&platform, &transport, &config)),
            Err(InstallError::DownloadFailed("offline".to_string()))
        );
        assert_eq!(platform.calls(), vec![format!("remove:{file}")]);
    }

    #[test]
    fn gta_cannot_be_installed() {
        let (result, events) = execute(
            &FakePlatform::new(),
            &FakeTransport::default(),
            ComponentId::Gta,
        );
        assert_eq!(result, Err(InstallError::NotInstallable));
        assert!(events.is_empty());
    }

    #[test]
    fn installs_only_the_pinned_voice_package_of_the_selected_channel() {
        use crate::config::VoiceChannel;
        let mut config = Config::embedded();
        for (channel, manifest) in [
            (
                VoiceChannel::Stable,
                r#"{"currentVersion":"1.3.0","currentBetaVersion":"1.4.0"}"#,
            ),
            (
                VoiceChannel::Beta,
                r#"{"currentVersion":"1.2.5","currentBetaVersion":"1.3.0"}"#,
            ),
        ] {
            config.voice_plugin.channel = channel;
            let package = format!("{DOWNLOADS}\\GVMP-Voice-1.3.0.ts3_plugin");
            let platform = fixtures::with_teamspeak(FakePlatform::new()).hash(
                &package,
                &config.voice_plugin.target().sha256.to_uppercase(),
            );
            let transport = FakeTransport {
                manifest: Some(manifest),
                ..FakeTransport::default()
            };
            let (result, _) =
                execute_with(&config, &platform, &transport, ComponentId::VoicePlugin);
            assert_eq!(result, Ok(()));
            assert_eq!(
                transport.requests.lock().unwrap().as_slice(),
                [
                    "manifest:https://cdn.gvmp.de/s/live/ts-plugin/version.json".to_string(),
                    format!("download:https://cdn.gvmp.de/s/live/ts-plugin/GVMP-Voice-1.3.0.ts3_plugin->{package}"),
                ]
            );
            assert_eq!(
                platform.calls(),
                vec![
                    format!("run:{}\\package_inst.exe {package}", fixtures::TS_DIR),
                    format!("remove:{package}"),
                ]
            );
        }
    }

    #[test]
    fn rejects_invalid_or_unapproved_voice_versions_before_downloading() {
        let platform = fixtures::with_teamspeak(FakePlatform::new());
        for manifest in [
            "not JSON",
            r#"{"currentTeamVersion":"1.3.0","currentBetaVersion":"1.3.0"}"#,
            r#"{"currentVersion":"1.2.5"}"#,
            r#"{"currentVersion":"1.4.0"}"#,
            r#"{"currentVersion":"1.3.0/other"}"#,
        ] {
            let transport = FakeTransport {
                manifest: Some(manifest),
                ..FakeTransport::default()
            };
            let (result, _) = execute(&platform, &transport, ComponentId::VoicePlugin);
            assert_eq!(result, Err(InstallError::VersionLookupFailed));
            assert_eq!(transport.requests.lock().unwrap().len(), 1);
        }
        assert!(platform.calls().is_empty());
    }

    #[test]
    fn a_failed_voice_lookup_never_starts_an_install() {
        let platform = fixtures::with_teamspeak(FakePlatform::new());
        let mut config = Config::embedded();
        let mut transport = FakeTransport::default();
        transport.failures.insert(
            config.voice_plugin.version_url.clone(),
            TransportError::Failed("offline".into()),
        );
        let (result, _) = execute_with(&config, &platform, &transport, ComponentId::VoicePlugin);
        assert_eq!(result, Err(InstallError::DownloadFailed("offline".into())));
        config.voice_plugin.version_url = "https://example.com/version.json".into();
        let (result, _) = execute_with(&config, &platform, &transport, ComponentId::VoicePlugin);
        assert_eq!(result, Err(InstallError::HostNotAllowed));
        assert_eq!(transport.requests.lock().unwrap().len(), 1);
        assert!(platform.calls().is_empty());
    }

    #[test]
    fn refuses_unreadable_or_wrong_voice_hashes_and_removes_the_download() {
        let mut config = Config::embedded();
        let package = format!("{DOWNLOADS}\\GVMP-Voice-1.3.0.ts3_plugin");
        for platform in [
            FakePlatform::new(),
            FakePlatform::new().hash(&package, &config.voice_plugin.previous[0].sha256),
        ] {
            let platform = fixtures::with_teamspeak(platform);
            let (result, _) = execute_with(
                &config,
                &platform,
                &FakeTransport::default(),
                ComponentId::VoicePlugin,
            );
            assert_eq!(result, Err(InstallError::ChecksumMismatch));
            assert_eq!(platform.calls(), vec![format!("remove:{package}")]);
        }
        config.voice_plugin.stable.sha256.clear();
        let transport = FakeTransport::default();
        let platform = fixtures::with_teamspeak(FakePlatform::new());
        let (result, _) = execute_with(&config, &platform, &transport, ComponentId::VoicePlugin);
        assert_eq!(result, Err(InstallError::VersionLookupFailed));
        assert!(transport.requests.lock().unwrap().is_empty());
    }

    #[test]
    fn never_reinstalls_or_downgrades_a_known_current_or_newer_plugin() {
        use crate::config::VoiceChannel;
        let mut config = Config::embedded();
        config.voice_plugin.beta = Some(config.voice_plugin.previous[0].clone());
        let platform = fixtures::complete().hash(
            &fixtures::voice_dll(),
            &config.voice_plugin.stable.dll_sha256,
        );
        let transport = FakeTransport::default();
        for channel in [VoiceChannel::Beta, VoiceChannel::Stable] {
            config.voice_plugin.channel = channel;
            let (result, _) =
                execute_with(&config, &platform, &transport, ComponentId::VoicePlugin);
            assert_eq!(result, Err(InstallError::NotInstallable));
        }
        assert!(transport.requests.lock().unwrap().is_empty());
    }

    #[test]
    fn distinguishes_missing_teamspeak_and_missing_package_installer() {
        let (result, _) = execute(
            &FakePlatform::new(),
            &FakeTransport::default(),
            ComponentId::VoicePlugin,
        );
        assert_eq!(result, Err(InstallError::TeamspeakMissing));

        let platform =
            FakePlatform::new().file(&format!("{}\\ts3client_win64.exe", fixtures::TS_DIR));
        let (result, _) = execute(
            &platform,
            &FakeTransport::default(),
            ComponentId::VoicePlugin,
        );
        assert_eq!(result, Err(InstallError::PackageInstallerMissing));
    }

    #[test]
    fn serializes_errors_with_stable_codes() {
        assert_eq!(
            serde_json::to_string(&InstallError::SignatureInvalid).unwrap(),
            r#"{"code":"signature_invalid"}"#
        );
        assert_eq!(
            serde_json::to_string(&InstallError::PublisherMismatch("X".to_string())).unwrap(),
            r#"{"code":"publisher_mismatch","detail":"X"}"#
        );
    }
}
