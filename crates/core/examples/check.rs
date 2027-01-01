#[cfg(windows)]
fn main() {
    use gvmp_launcher_core::config::Config;
    use gvmp_launcher_core::detect::{self, discord, teamspeak, voice_plugin, Context};
    use gvmp_launcher_core::launch;
    use gvmp_launcher_core::model::Settings;
    use gvmp_launcher_core::platform::windows::WindowsPlatform;
    use gvmp_launcher_core::platform::{PlainRequest, Platform};

    let platform = WindowsPlatform::new();
    let config = Config::embedded();
    let arguments: Vec<String> = std::env::args().skip(1).collect();

    if arguments.first().map(String::as_str) == Some("--prepare") {
        let Some(endpoint) = config.server.preconnect_endpoint.as_deref() else {
            println!("no preconnect endpoint configured");
            return;
        };
        let probe = PlainRequest {
            method: "GET",
            path: "/info.json".to_string(),
            user_agent: "GVMP-Launcher-Check".to_string(),
            body: None,
        };
        let connect = |label: &str| {
            let reply = platform.plain_http(endpoint, &probe);
            println!("{label}: {:?}", reply.map(|reply| reply.connect_ms));
        };
        connect("connect before (ms)");
        let preparation = launch::preconnect(&platform, endpoint);
        println!("prepared: {}", preparation.ready);
        match preparation.settings {
            Some(profile) => println!("info.json: {profile:?}"),
            None => println!("No valid server profile. The launcher will use fallback settings."),
        }
        connect("connect after (ms)");
        return;
    }

    let settings = Settings::default();
    let detection = detect::detect(&Context {
        platform: &platform,
        config: &config,
        settings: &settings,
    });
    let mut state = detection.launcher_state();
    for component in &mut state.components {
        component.detail = None;
    }
    let report = serde_json::json!({
        "state": state,
        "fivemProtocolRegistered": detection.fivem.protocol_registered,
        "discordRunning": discord::is_running(&platform),
        "teamspeakRunning": platform.process_running(teamspeak::CLIENT_EXE),
        "voicePortOpen": platform.local_port_open(config.teamspeak.voice_port),
        "teamspeakConnected": matches!(
            voice_plugin::teamspeak_link(&platform, &config.teamspeak),
            voice_plugin::TeamspeakLink::Connected { .. }
        ),
        "discordSignedIn": config
            .discord_application_id
            .as_deref()
            .map(|application| matches!(discord::account(&platform, application), discord::DiscordAccount::SignedIn { .. })),
        "fivemProcesses": detection
            .fivem
            .dir()
            .map(|dir| platform.processes_in(dir)),
    });
    println!("{}", serde_json::to_string_pretty(&report).unwrap());
    for (index, file) in arguments.iter().enumerate() {
        println!("File {}: {:?}", index + 1, platform.verify_signature(file));
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("This diagnostic only runs on Windows.");
}
