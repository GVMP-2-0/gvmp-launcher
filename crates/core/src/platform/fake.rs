use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Mutex;

use super::{
    is_fivem_process, GameSettingsError, Hive, KnownDir, LocalReply, PlainReply, PlainRequest,
    Platform, PlatformError, Signature,
};
use crate::winpath;

pub const LOCAL: &str = "C:\\Users\\Test\\AppData\\Local";
pub const ROAMING: &str = "C:\\Users\\Test\\AppData\\Roaming";
pub const PROGRAM_FILES: &str = "C:\\Program Files";
pub const PROGRAM_FILES_X86: &str = "C:\\Program Files (x86)";
pub const PROGRAM_DATA: &str = "C:\\ProgramData";
pub const DESKTOP: &str = "C:\\Users\\Test\\Desktop";

#[derive(Debug, Clone)]
pub enum Effect {
    File(String),
    Write(String, String),
    Pipe(String),
    Port(u16),
    Process(String),
    Exit(String),
    Local(u16, String, Option<String>),
    Http(Option<u16>),
}

#[derive(Default)]
struct World {
    files: HashMap<String, (String, String)>,
    dirs: HashSet<String>,
    processes: HashSet<String>,
    pipes: HashSet<String>,
    ports: HashSet<u16>,
    local: HashMap<(u16, String), String>,
    http_status: Option<u16>,
    info_responses: VecDeque<String>,
    slept_ms: u64,
    scheduled: Vec<(u64, Effect)>,
    calls: Vec<String>,
    game_settings: HashMap<String, HashMap<String, String>>,
}

impl World {
    fn apply(&mut self, effect: Effect) {
        match effect {
            Effect::File(path) => {
                self.files
                    .insert(key(&path), (winpath::normalize(&path), String::new()));
            }
            Effect::Write(path, content) => {
                self.files
                    .insert(key(&path), (winpath::normalize(&path), content));
            }
            Effect::Pipe(name) => {
                self.pipes.insert(name);
            }
            Effect::Port(port) => {
                self.ports.insert(port);
            }
            Effect::Process(name) => {
                self.processes.insert(key(&name));
            }
            Effect::Exit(dir) => {
                self.processes
                    .retain(|process| !is_fivem_process(process, &dir));
            }
            Effect::Local(port, path, Some(body)) => {
                self.local.insert((port, path), body);
            }
            Effect::Local(port, path, None) => {
                self.local.remove(&(port, path));
            }
            Effect::Http(status) => {
                self.http_status = status;
            }
        }
    }
}

#[derive(Default)]
pub struct FakePlatform {
    registry: HashMap<(Hive, String, String), String>,
    signatures: HashMap<String, Signature>,
    hashes: HashMap<String, String>,
    run_results: HashMap<String, Result<u32, PlatformError>>,
    run_effects: HashMap<String, Vec<Effect>>,
    failing_uris: HashSet<String>,
    failing_shell: HashSet<String>,
    slow_http: bool,
    failing_starts: HashSet<String>,
    ignores_close: bool,
    survives_terminate: bool,
    no_desktop: bool,
    failing_shortcut: bool,
    settings_unavailable: bool,
    pipe_replies: HashMap<String, Vec<u8>>,
    shell_effects: HashMap<String, Vec<Effect>>,
    uri_effects: HashMap<String, Vec<Effect>>,
    start_effects: HashMap<String, Vec<Effect>>,
    world: Mutex<World>,
}

fn key(path: &str) -> String {
    winpath::normalize(path).to_ascii_lowercase()
}

impl FakePlatform {
    pub fn new() -> Self {
        let platform = Self::default();
        platform.world.lock().unwrap().http_status = Some(200);
        platform
    }

    pub fn file(self, path: &str) -> Self {
        self.file_with(path, "")
    }

    pub fn settings_unavailable(mut self) -> Self {
        self.settings_unavailable = true;
        self
    }

    pub fn info_response(self, body: &str) -> Self {
        self.world
            .lock()
            .unwrap()
            .info_responses
            .push_back(body.to_string());
        self
    }

    pub fn game_settings(&self, dir: &str) -> Option<HashMap<String, String>> {
        self.world
            .lock()
            .unwrap()
            .game_settings
            .get(&key(dir))
            .cloned()
    }

    pub fn file_with(self, path: &str, content: &str) -> Self {
        self.world
            .lock()
            .unwrap()
            .files
            .insert(key(path), (winpath::normalize(path), content.to_string()));
        self
    }

    pub fn dir(self, path: &str) -> Self {
        self.world.lock().unwrap().dirs.insert(key(path));
        self
    }

    pub fn registry(mut self, hive: Hive, registry_key: &str, value: &str, data: &str) -> Self {
        self.registry.insert(
            (
                hive,
                registry_key.to_ascii_lowercase(),
                value.to_ascii_lowercase(),
            ),
            data.to_string(),
        );
        self
    }

    pub fn process(self, name: &str) -> Self {
        self.world
            .lock()
            .unwrap()
            .apply(Effect::Process(name.to_string()));
        self
    }

    pub fn pipe(self, name: &str) -> Self {
        self.world
            .lock()
            .unwrap()
            .apply(Effect::Pipe(name.to_string()));
        self
    }

    pub fn port(self, port: u16) -> Self {
        self.world.lock().unwrap().apply(Effect::Port(port));
        self
    }

    pub fn local(self, port: u16, path: &str, body: &str) -> Self {
        self.world.lock().unwrap().apply(Effect::Local(
            port,
            path.to_string(),
            Some(body.to_string()),
        ));
        self
    }

    pub fn http_status(self, status: Option<u16>) -> Self {
        self.world.lock().unwrap().apply(Effect::Http(status));
        self
    }

    pub fn pipe_reply(mut self, name: &str, reply: Vec<u8>) -> Self {
        self.pipe_replies.insert(name.to_string(), reply);
        self.pipe(name)
    }

    pub fn ignores_close(mut self) -> Self {
        self.ignores_close = true;
        self
    }

    pub fn survives_terminate(mut self) -> Self {
        self.survives_terminate = true;
        self
    }

    pub fn without_desktop(mut self) -> Self {
        self.no_desktop = true;
        self
    }

    pub fn failing_shortcut(mut self) -> Self {
        self.failing_shortcut = true;
        self
    }

    pub fn on_shell(mut self, target: &str, effect: Effect) -> Self {
        self.shell_effects
            .entry(target.to_string())
            .or_default()
            .push(effect);
        self
    }

    pub fn signature(mut self, path: &str, trusted: bool, publisher: Option<&str>) -> Self {
        self.signatures.insert(
            key(path),
            Signature {
                trusted,
                publisher: publisher.map(str::to_string),
            },
        );
        self
    }

    pub fn hash(mut self, path: &str, hash: &str) -> Self {
        self.hashes.insert(key(path), hash.to_string());
        self
    }

    pub fn run_result(mut self, exe_name: &str, result: Result<u32, PlatformError>) -> Self {
        self.run_results
            .insert(exe_name.to_ascii_lowercase(), result);
        self
    }

    pub fn on_run(mut self, exe_name: &str, effect: Effect) -> Self {
        self.run_effects
            .entry(exe_name.to_ascii_lowercase())
            .or_default()
            .push(effect);
        self
    }

    pub fn failing_uri(mut self, uri: &str) -> Self {
        self.failing_uris.insert(uri.to_string());
        self
    }

    pub fn failing_shell(mut self, target: &str) -> Self {
        self.failing_shell.insert(target.to_string());
        self
    }

    pub fn slow_http(mut self) -> Self {
        self.slow_http = true;
        self
    }

    pub fn failing_start(mut self, exe_name: &str) -> Self {
        self.failing_starts.insert(exe_name.to_ascii_lowercase());
        self
    }

    pub fn on_uri(mut self, uri: &str, effect: Effect) -> Self {
        self.uri_effects
            .entry(uri.to_string())
            .or_default()
            .push(effect);
        self
    }

    pub fn on_start(mut self, exe_name: &str, effect: Effect) -> Self {
        self.start_effects
            .entry(exe_name.to_ascii_lowercase())
            .or_default()
            .push(effect);
        self
    }

    pub fn after_ms(self, ms: u64, effect: Effect) -> Self {
        self.world.lock().unwrap().scheduled.push((ms, effect));
        self
    }

    pub fn calls(&self) -> Vec<String> {
        self.world.lock().unwrap().calls.clone()
    }

    pub fn slept_ms(&self) -> u64 {
        self.world.lock().unwrap().slept_ms
    }

    pub fn has_file(&self, path: &str) -> bool {
        self.file_exists(path)
    }

    fn record(&self, call: String, effects: Option<&Vec<Effect>>) {
        let mut world = self.world.lock().unwrap();
        world.calls.push(call);
        if let Some(effects) = effects {
            for effect in effects {
                world.apply(effect.clone());
            }
        }
    }
}

impl Platform for FakePlatform {
    fn known_dir(&self, dir: KnownDir) -> Option<String> {
        if dir == KnownDir::Desktop && self.no_desktop {
            return None;
        }
        Some(
            match dir {
                KnownDir::LocalAppData => LOCAL,
                KnownDir::RoamingAppData => ROAMING,
                KnownDir::ProgramFiles => PROGRAM_FILES,
                KnownDir::ProgramFilesX86 => PROGRAM_FILES_X86,
                KnownDir::ProgramData => PROGRAM_DATA,
                KnownDir::Desktop => DESKTOP,
            }
            .to_string(),
        )
    }

    fn registry_string(&self, hive: Hive, registry_key: &str, value: &str) -> Option<String> {
        self.registry
            .get(&(
                hive,
                registry_key.to_ascii_lowercase(),
                value.to_ascii_lowercase(),
            ))
            .cloned()
    }

    fn file_exists(&self, path: &str) -> bool {
        self.world.lock().unwrap().files.contains_key(&key(path))
    }

    fn dir_exists(&self, path: &str) -> bool {
        let world = self.world.lock().unwrap();
        let wanted = key(path);
        let prefix = format!("{wanted}\\");
        world.dirs.contains(&wanted)
            || world.dirs.iter().any(|dir| dir.starts_with(&prefix))
            || world.files.keys().any(|file| file.starts_with(&prefix))
    }

    fn read_text(&self, path: &str) -> Option<String> {
        self.world
            .lock()
            .unwrap()
            .files
            .get(&key(path))
            .map(|(_, content)| content.clone())
    }

    fn file_len(&self, path: &str) -> Option<u64> {
        self.world
            .lock()
            .unwrap()
            .files
            .get(&key(path))
            .map(|(_, content)| content.len() as u64)
    }

    fn read_from(&self, path: &str, offset: u64) -> Option<Vec<u8>> {
        self.world
            .lock()
            .unwrap()
            .files
            .get(&key(path))
            .map(|(_, content)| {
                content
                    .as_bytes()
                    .get(offset as usize..)
                    .unwrap_or_default()
                    .to_vec()
            })
    }

    fn list_dir(&self, path: &str) -> Vec<String> {
        let world = self.world.lock().unwrap();
        let prefix = format!("{}\\", key(path));
        let mut names: Vec<String> = world
            .files
            .iter()
            .filter(|(file_key, _)| file_key.starts_with(&prefix))
            .filter_map(|(_, (original, _))| {
                original[prefix.len()..]
                    .split('\\')
                    .next()
                    .map(str::to_string)
            })
            .collect();
        names.sort();
        names.dedup();
        names
    }

    fn create_dir_all(&self, path: &str) -> bool {
        self.world.lock().unwrap().dirs.insert(key(path));
        true
    }

    fn remove_file(&self, path: &str) {
        let mut world = self.world.lock().unwrap();
        world.files.remove(&key(path));
        world
            .calls
            .push(format!("remove:{}", winpath::normalize(path)));
    }

    fn sha256_file(&self, path: &str) -> Option<String> {
        self.hashes.get(&key(path)).cloned()
    }

    fn process_running(&self, exe_name: &str) -> bool {
        let wanted = exe_name.to_ascii_lowercase();
        self.world
            .lock()
            .unwrap()
            .processes
            .iter()
            .any(|process| winpath::file_name(process) == wanted)
    }

    fn processes_in(&self, dir: &str) -> usize {
        self.world
            .lock()
            .unwrap()
            .processes
            .iter()
            .filter(|process| is_fivem_process(process, dir))
            .count()
    }

    fn sync_game_settings(
        &self,
        dir: &str,
        entries: &[(&str, String)],
    ) -> Result<(), GameSettingsError> {
        if self.settings_unavailable {
            return Err(GameSettingsError::Unavailable);
        }
        let expected = entries
            .iter()
            .map(|(name, value)| (name.to_string(), value.clone()))
            .collect();
        if self.game_settings(dir).as_ref() == Some(&expected) {
            return Ok(());
        }
        if self.processes_in(dir) != 0 {
            return Err(GameSettingsError::Running);
        }
        self.world
            .lock()
            .unwrap()
            .game_settings
            .insert(key(dir), expected);
        Ok(())
    }

    fn close_windows_in(&self, dir: &str) {
        let mut world = self.world.lock().unwrap();
        world.calls.push(format!("close:{dir}"));
        if !self.ignores_close {
            world.apply(Effect::Exit(dir.to_string()));
        }
    }

    fn terminate_in(&self, dir: &str) {
        let mut world = self.world.lock().unwrap();
        world.calls.push(format!("terminate:{dir}"));
        if !self.survives_terminate {
            world.apply(Effect::Exit(dir.to_string()));
        }
    }

    fn pipe_exists(&self, name: &str) -> bool {
        self.world.lock().unwrap().pipes.contains(name)
    }

    fn pipe_exchange(&self, name: &str, _request: &[u8]) -> Option<Vec<u8>> {
        if !self.pipe_exists(name) {
            return None;
        }
        self.pipe_replies.get(name).cloned()
    }

    fn local_port_open(&self, port: u16) -> bool {
        self.world.lock().unwrap().ports.contains(&port)
    }

    fn local_get(&self, port: u16, path: &str) -> Option<LocalReply> {
        let world = self.world.lock().unwrap();
        if !world.ports.contains(&port) {
            return None;
        }
        Some(match world.local.get(&(port, path.to_string())) {
            Some(body) => LocalReply {
                status: 200,
                body: body.clone(),
            },
            None => LocalReply {
                status: 404,
                body: String::new(),
            },
        })
    }

    fn open_uri(&self, uri: &str) -> Result<(), PlatformError> {
        if self.failing_uris.contains(uri) {
            self.record(format!("uri-failed:{uri}"), None);
            return Err(PlatformError::Failed("no handler".to_string()));
        }
        self.record(format!("uri:{uri}"), self.uri_effects.get(uri));
        Ok(())
    }

    fn open_from_shell(&self, target: &str) -> Result<(), PlatformError> {
        if self.failing_shell.contains(target) {
            self.record(format!("shell-failed:{target}"), None);
            return Err(PlatformError::Failed("shell refused".to_string()));
        }
        self.record(format!("shell:{target}"), self.shell_effects.get(target));
        Ok(())
    }

    fn plain_http(&self, endpoint: &str, request: &PlainRequest) -> Option<PlainReply> {
        self.record(
            format!(
                "http:{} {} @{endpoint} [{}] {}",
                request.method,
                request.path,
                request.user_agent,
                request.body.as_deref().unwrap_or_default()
            ),
            None,
        );
        let status = self.world.lock().unwrap().http_status;
        Some(PlainReply {
            connect_ms: if self.slow_http { 1040 } else { 20 },
            status,
        })
    }

    fn server_info(&self, endpoint: &str) -> Option<super::ServerInfo> {
        let response = self.plain_http(
            endpoint,
            &PlainRequest {
                method: "GET",
                path: "/info.json".into(),
                user_agent: crate::launch::CLIENT_AGENT.into(),
                body: None,
            },
        )?;
        if response.status != Some(200) {
            return None;
        }
        let body = self.world.lock().unwrap().info_responses.pop_front();
        Some(super::ServerInfo {
            elapsed_ms: response.connect_ms,
            settings: body
                .and_then(|raw| crate::config::ClientSettings::from_info_json(raw.as_bytes())),
        })
    }

    fn start(&self, exe: &str, args: &[String]) -> Result<(), PlatformError> {
        let name = winpath::file_name(exe).to_ascii_lowercase();
        if self.failing_starts.contains(&name) {
            self.record(format!("start-failed:{exe}"), None);
            return Err(PlatformError::Failed("cannot start".to_string()));
        }
        self.record(
            format!("start:{exe} {}", args.join(" ")),
            self.start_effects.get(&name),
        );
        Ok(())
    }

    fn run_and_wait(&self, exe: &str, args: &[String]) -> Result<u32, PlatformError> {
        let name = winpath::file_name(exe).to_ascii_lowercase();
        let result = self.run_results.get(&name).cloned().unwrap_or(Ok(0));
        let effects = if result.is_ok() {
            self.run_effects.get(&name)
        } else {
            None
        };
        self.record(format!("run:{exe} {}", args.join(" ")), effects);
        result
    }

    fn verify_signature(&self, path: &str) -> Signature {
        self.signatures
            .get(&key(path))
            .cloned()
            .unwrap_or(Signature {
                trusted: false,
                publisher: None,
            })
    }

    fn create_shortcut(
        &self,
        link: &str,
        target: &str,
        _description: &str,
    ) -> Result<(), PlatformError> {
        if self.failing_shortcut {
            self.record(format!("shortcut-failed:{link}"), None);
            return Err(PlatformError::Failed("access denied".to_string()));
        }
        let created = vec![Effect::File(link.to_string())];
        self.record(format!("shortcut:{link}->{target}"), Some(&created));
        Ok(())
    }

    fn sleep_ms(&self, ms: u64) {
        let mut world = self.world.lock().unwrap();
        world.slept_ms += ms;
        let now = world.slept_ms;
        let (due, pending): (Vec<_>, Vec<_>) =
            world.scheduled.drain(..).partition(|(at, _)| *at <= now);
        world.scheduled = pending;
        for (_, effect) in due {
            world.apply(effect);
        }
    }
}
