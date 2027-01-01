#[cfg(test)]
pub mod fake;
#[cfg(windows)]
mod game_ini;
#[cfg(windows)]
mod server_info;
#[cfg(windows)]
pub mod windows;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameSettingsError {
    Running,
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hive {
    CurrentUser,
    LocalMachine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KnownDir {
    LocalAppData,
    RoamingAppData,
    ProgramFiles,
    ProgramFilesX86,
    ProgramData,
    Desktop,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub trusted: bool,
    pub publisher: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlatformError {
    Cancelled,
    Failed(String),
}

impl std::fmt::Display for PlatformError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PlatformError::Cancelled => write!(f, "cancelled"),
            PlatformError::Failed(message) => write!(f, "{message}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlainRequest {
    pub method: &'static str,
    pub path: String,
    pub user_agent: String,
    pub body: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlainReply {
    pub connect_ms: u64,
    pub status: Option<u16>,
}

#[derive(Debug)]
pub struct ServerInfo {
    pub elapsed_ms: u64,
    pub settings: Option<crate::config::ClientSettings>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalReply {
    pub status: u16,
    pub body: String,
}

const LOCAL_REPLY_LIMIT: usize = 64 * 1024;

pub trait Platform: Send + Sync {
    fn known_dir(&self, dir: KnownDir) -> Option<String>;
    fn registry_string(&self, hive: Hive, key: &str, value: &str) -> Option<String>;
    fn file_exists(&self, path: &str) -> bool;
    fn dir_exists(&self, path: &str) -> bool;
    fn read_text(&self, path: &str) -> Option<String>;
    fn file_len(&self, path: &str) -> Option<u64>;
    fn file_modified(&self, _path: &str) -> Option<std::time::SystemTime> {
        None
    }
    fn read_from(&self, path: &str, offset: u64) -> Option<Vec<u8>>;
    fn list_dir(&self, path: &str) -> Vec<String>;
    fn create_dir_all(&self, path: &str) -> bool;
    fn remove_file(&self, path: &str);
    fn sha256_file(&self, path: &str) -> Option<String>;
    fn process_running(&self, exe_name: &str) -> bool;
    fn processes_in(&self, dir: &str) -> usize;
    fn sync_game_settings(
        &self,
        dir: &str,
        entries: &[(&str, String)],
    ) -> Result<(), GameSettingsError>;
    fn close_windows_in(&self, dir: &str);
    fn terminate_in(&self, dir: &str);
    fn pipe_exists(&self, name: &str) -> bool;
    fn pipe_exchange(&self, name: &str, request: &[u8]) -> Option<Vec<u8>>;
    fn local_port_open(&self, port: u16) -> bool;
    fn local_get(&self, port: u16, path: &str) -> Option<LocalReply>;
    fn open_uri(&self, uri: &str) -> Result<(), PlatformError>;
    fn open_from_shell(&self, target: &str) -> Result<(), PlatformError>;
    fn plain_http(&self, endpoint: &str, request: &PlainRequest) -> Option<PlainReply>;
    fn server_info(&self, endpoint: &str) -> Option<ServerInfo>;
    fn start(&self, exe: &str, args: &[String]) -> Result<(), PlatformError>;
    fn run_and_wait(&self, exe: &str, args: &[String]) -> Result<u32, PlatformError>;
    fn verify_signature(&self, path: &str) -> Signature;
    fn create_shortcut(
        &self,
        link: &str,
        target: &str,
        description: &str,
    ) -> Result<(), PlatformError>;
    fn sleep_ms(&self, ms: u64);
}

pub fn registry_any(
    platform: &dyn Platform,
    hives: &[Hive],
    key: &str,
    value: &str,
) -> Option<String> {
    hives
        .iter()
        .find_map(|hive| platform.registry_string(*hive, key, value))
        .filter(|found| !found.trim().is_empty())
}

pub fn plain_http(
    endpoint: &str,
    request: &PlainRequest,
    timeout: std::time::Duration,
) -> Option<PlainReply> {
    use std::io::{Read, Write};
    use std::net::{TcpStream, ToSocketAddrs};

    let addresses: Vec<_> = endpoint.to_socket_addrs().ok()?.collect();
    let address = addresses
        .iter()
        .find(|address| address.is_ipv4())
        .or_else(|| addresses.first())?;
    let started = std::time::Instant::now();
    let mut stream = TcpStream::connect_timeout(address, timeout).ok()?;
    let connect_ms = started.elapsed().as_millis() as u64;
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));

    let body = request.body.as_deref().unwrap_or_default();
    let mut message = format!(
        "{} {} HTTP/1.1\r\nHost: {endpoint}\r\nUser-Agent: {}\r\nAccept: */*\r\nConnection: close\r\n",
        request.method, request.path, request.user_agent
    );
    if request.body.is_some() {
        message.push_str(&format!(
            "Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n",
            body.len()
        ));
    }
    message.push_str("\r\n");
    message.push_str(body);
    stream.write_all(message.as_bytes()).ok()?;

    let mut buffer = [0u8; 64];
    let read = stream.read(&mut buffer).unwrap_or(0);
    let status = std::str::from_utf8(&buffer[..read])
        .ok()
        .and_then(|head| head.split_whitespace().nth(1))
        .and_then(|code| code.parse().ok());
    Some(PlainReply { connect_ms, status })
}

fn parse_local_reply(response: &[u8], finished: bool) -> Option<LocalReply> {
    let head_end = response.windows(4).position(|part| part == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&response[..head_end]).ok()?;
    let status = head.split_whitespace().nth(1)?.parse().ok()?;
    let body = &response[head_end + 4..];
    let length = head
        .lines()
        .skip(1)
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.trim().eq_ignore_ascii_case("content-length"))
        .and_then(|(_, value)| value.trim().parse::<usize>().ok());
    let body = match length {
        Some(length) if body.len() >= length => &body[..length],
        None if finished => body,
        _ => return None,
    };
    Some(LocalReply {
        status,
        body: String::from_utf8_lossy(body).into_owned(),
    })
}

pub fn local_get(
    port: u16,
    path: &str,
    connect_timeout: std::time::Duration,
    read_timeout: std::time::Duration,
) -> Option<LocalReply> {
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpStream};

    let address = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&address, connect_timeout).ok()?;
    let _ = stream.set_read_timeout(Some(read_timeout));
    let _ = stream.set_write_timeout(Some(read_timeout));
    let message = format!(
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAccept: application/json\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(message.as_bytes()).ok()?;

    let mut response = Vec::new();
    let mut buffer = [0u8; 2048];
    loop {
        if let Some(reply) = parse_local_reply(&response, false) {
            return Some(reply);
        }
        if response.len() > LOCAL_REPLY_LIMIT {
            return None;
        }
        match stream.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(read) => response.extend_from_slice(&buffer[..read]),
        }
    }
    parse_local_reply(&response, true)
}

#[cfg(any(test, windows))]
fn is_fivem_process(path: &str, dir: &str) -> bool {
    let dir = dir.trim_end_matches('\\');
    let Some((head, tail)) = path.split_at_checked(dir.len()) else {
        return false;
    };
    if !dir.contains('\\') || !head.eq_ignore_ascii_case(dir) {
        return false;
    }
    let Some(relative) = tail.strip_prefix('\\') else {
        return false;
    };
    if relative.eq_ignore_ascii_case(crate::detect::fivem::EXE) {
        return true;
    }
    let relative = relative.to_ascii_lowercase();
    let Some(name) = relative.strip_prefix(r"fivem.app\data\cache\subprocess\fivem_") else {
        return false;
    };
    let role = match name.strip_prefix('b').and_then(|s| s.split_once('_')) {
        Some((build, role)) if !build.is_empty() && build.bytes().all(|b| b.is_ascii_digit()) => {
            role
        }
        _ => name,
    };
    matches!(
        role.strip_suffix(".exe").unwrap_or(role),
        "gtaprocess"
            | "gameprocess"
            | "gameruntime"
            | "chromebrowser"
            | "dumpserver"
            | "roslauncher"
            | "rosservice"
            | "fxnode"
    )
}

pub fn shell_target_supported(target: &str) -> bool {
    !target.is_empty()
        && !target.starts_with(['/', '-'])
        && !target
            .chars()
            .any(|character| character == '"' || character == ',' || character.is_control())
}

pub fn sha256_hex(reader: &mut dyn std::io::Read) -> std::io::Result<String> {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

pub fn decode_text(bytes: &[u8]) -> String {
    match bytes {
        [0xFF, 0xFE, rest @ ..] => {
            let units: Vec<u16> = rest
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| u16::from_le_bytes(*pair))
                .collect();
            String::from_utf16_lossy(&units)
        }
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_known_vector() {
        let mut input: &[u8] = b"abc";
        assert_eq!(
            sha256_hex(&mut input).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    fn serve_once(reply: &'static str) -> (String, std::thread::JoinHandle<String>) {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("127.0.0.1:{}", listener.local_addr().unwrap().port());
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0u8; 1024];
            let read = stream.read(&mut request).unwrap();
            stream.write_all(reply.as_bytes()).unwrap();
            String::from_utf8_lossy(&request[..read]).into_owned()
        });
        (endpoint, server)
    }

    #[test]
    fn plain_http_sends_a_form_post_and_reads_the_status() {
        let (endpoint, server) = serve_once("HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}");
        let request = PlainRequest {
            method: "POST",
            path: "/client".to_string(),
            user_agent: "CitizenFX/1".to_string(),
            body: Some("method=initConnect&name=_".to_string()),
        };
        let reply = plain_http(&endpoint, &request, std::time::Duration::from_secs(3)).unwrap();
        assert_eq!(reply.status, Some(200));
        let sent = server.join().unwrap();
        assert!(sent.starts_with("POST /client HTTP/1.1\r\n"), "{sent}");
        assert!(sent.contains(&format!("Host: {endpoint}\r\n")));
        assert!(sent.contains("User-Agent: CitizenFX/1\r\n"));
        assert!(sent.contains("Content-Length: 25\r\n"));
        assert!(sent.ends_with("\r\n\r\nmethod=initConnect&name=_"));
    }

    #[test]
    fn plain_http_sends_a_get_without_body_headers() {
        let (endpoint, server) = serve_once("HTTP/1.1 404 Not Found\r\n\r\n");
        let request = PlainRequest {
            method: "GET",
            path: "/info.json".to_string(),
            user_agent: "CitizenFX/1".to_string(),
            body: None,
        };
        let reply = plain_http(&endpoint, &request, std::time::Duration::from_secs(3)).unwrap();
        assert_eq!(reply.status, Some(404));
        let sent = server.join().unwrap();
        assert!(sent.starts_with("GET /info.json HTTP/1.1\r\n"));
        assert!(!sent.contains("Content-Length"));
    }

    #[test]
    fn plain_http_gives_up_quietly_without_a_server() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("127.0.0.1:{}", listener.local_addr().unwrap().port());
        drop(listener);
        let request = PlainRequest {
            method: "GET",
            path: "/".to_string(),
            user_agent: "x".to_string(),
            body: None,
        };
        let timeout = std::time::Duration::from_millis(500);
        assert_eq!(plain_http(&endpoint, &request, timeout), None);
        assert_eq!(plain_http("no port here", &request, timeout), None);
    }

    #[test]
    fn local_get_reads_status_and_body_without_an_origin_header() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0u8; 1024];
            let read = stream.read(&mut request).unwrap();
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\ncontent-length: 18\r\n\r\n{\"connected\":true}")
                .unwrap();
            std::thread::sleep(std::time::Duration::from_millis(300));
            String::from_utf8_lossy(&request[..read]).into_owned()
        });
        let started = std::time::Instant::now();
        let timeout = std::time::Duration::from_secs(3);
        let reply = local_get(port, "/teamspeak-id", timeout, timeout).unwrap();
        assert!(started.elapsed() < std::time::Duration::from_millis(250));
        assert_eq!(reply.status, 200);
        assert_eq!(reply.body, "{\"connected\":true}");
        let sent = server.join().unwrap();
        assert!(sent.starts_with("GET /teamspeak-id HTTP/1.1\r\n"), "{sent}");
        assert!(sent.contains(&format!("Host: 127.0.0.1:{port}\r\n")));
        assert!(!sent.to_ascii_lowercase().contains("origin:"));
    }

    #[test]
    fn local_get_reads_until_the_end_without_a_length() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0u8; 1024];
            let _ = stream.read(&mut request).unwrap();
            stream
                .write_all(b"HTTP/1.1 403 Forbidden\r\n\r\nno")
                .unwrap();
        });
        let timeout = std::time::Duration::from_secs(3);
        let reply = local_get(port, "/teamspeak-id", timeout, timeout).unwrap();
        server.join().unwrap();
        assert_eq!(
            reply,
            LocalReply {
                status: 403,
                body: "no".to_string()
            }
        );
    }

    #[test]
    fn local_get_gives_up_quietly_without_a_listener() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let timeout = std::time::Duration::from_millis(300);
        assert_eq!(local_get(port, "/teamspeak-id", timeout, timeout), None);
    }

    #[test]
    fn recognises_only_fivem_and_its_own_subprocesses() {
        let dir = "C:\\Users\\a\\AppData\\Local\\FiveM";
        assert!(is_fivem_process(
            "c:\\users\\A\\appdata\\local\\fivem\\FiveM.exe",
            dir
        ));
        assert!(is_fivem_process(
            "C:\\Users\\a\\AppData\\Local\\FiveM\\FiveM.app\\data\\cache\\subprocess\\FiveM_b3889_GTAProcess.exe",
            &format!("{dir}\\")
        ));
        let game = r"D:\FiveM";
        let subprocess = r"FiveM.app\data\cache\subprocess";
        assert!(is_fivem_process(r"D:\FiveM\FiveM.exe", game));
        for name in [
            "GTAProcess.exe",
            "b3258_GameProcess.exe",
            "ChromeBrowser",
            "DumpServer",
        ] {
            assert!(is_fivem_process(
                &format!(r"{game}\{subprocess}\FiveM_{name}"),
                game
            ));
        }
        for path in [
            r"D:\FiveM2\FiveM.exe",
            r"D:\FiveM\other\FiveM.exe",
            r"D:\FiveM\editor.exe",
            r"D:\FiveM\FiveM_Helper.exe",
            r"D:\FiveM\FiveM.app\data\cache\subprocess\other.exe",
            r"D:\FiveM\FiveM.app\data\cache\subprocess\FiveM_b123_Other.exe",
            r"D:\FiveM\FiveM.app\data\cache\subprocess\FiveM_cl2_GTAProcess.exe",
            r"D:\FiveM\FiveM.app\data\cache\subprocess\FiveM_b123_GTAProcess.exe.old",
            r"D:\FiveM\FiveM.app\data\cache\subprocess\FiveM_bx_GTAProcess.exe",
        ] {
            assert!(!is_fivem_process(path, game), "{path}");
        }
        assert!(!is_fivem_process(dir, dir));
        assert!(!is_fivem_process("C:\\FiveM.exe", "C:\\"));
        assert!(!is_fivem_process(
            "C:\\Windows\\explorer.exe",
            "C:\\Windows"
        ));
    }

    #[test]
    fn accepts_only_shell_targets_explorer_cannot_misread() {
        assert!(shell_target_supported("fivem://connect/gig.gvmp.de"));
        assert!(shell_target_supported(
            "C:\\Users\\a b\\AppData\\Local\\FiveM\\FiveM.exe"
        ));
        assert!(!shell_target_supported(""));
        assert!(!shell_target_supported("/select,C:\\Windows"));
        assert!(!shell_target_supported("fivem://connect/a,b"));
        assert!(!shell_target_supported("fivem://connect/\"x\""));
    }

    #[test]
    fn decodes_utf16_and_utf8_text() {
        assert_eq!(decode_text(&[0xFF, 0xFE, b'A', 0, b'B', 0]), "AB");
        assert_eq!(decode_text("Größe".as_bytes()), "Größe");
    }
}
