use std::io::Read;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use reqwest::blocking::{Client, Response};
use reqwest::{header, redirect, StatusCode};

use super::ServerInfo;
use crate::config::ClientSettings;

const LIMIT: usize = 128 * 1024;
const TIMEOUT: Duration = Duration::from_secs(6);

static CLIENT: LazyLock<Option<Client>> = LazyLock::new(|| {
    Client::builder()
        .user_agent(crate::launch::CLIENT_AGENT)
        .redirect(redirect::Policy::none())
        .no_proxy()
        .pool_max_idle_per_host(0)
        .build()
        .ok()
});

pub(super) fn fetch(endpoint: &str) -> Option<ServerInfo> {
    let (host, port) = endpoint.rsplit_once(':')?;
    if port.parse::<u16>().ok()? == 0
        || host.is_empty()
        || !host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-:[]".contains(&b))
    {
        return None;
    }
    let request = CLIENT
        .as_ref()?
        .get(format!("http://{endpoint}/info.json"))
        .header(header::CONNECTION, "close")
        .timeout(TIMEOUT);
    let start = Instant::now();
    let response = request.send().ok()?;
    let elapsed_ms = start.elapsed().as_millis() as u64;
    if response.status() != StatusCode::OK {
        return None;
    }
    Some(ServerInfo {
        elapsed_ms,
        settings: settings(response),
    })
}

fn settings(response: Response) -> Option<ClientSettings> {
    let expected = response.content_length();
    if expected.is_some_and(|size| size > LIMIT as u64) {
        return None;
    }
    let mut body = Vec::new();
    response
        .take(LIMIT as u64 + 1)
        .read_to_end(&mut body)
        .ok()?;
    if body.len() > LIMIT || expected.is_some_and(|size| size != body.len() as u64) {
        return None;
    }
    ClientSettings::from_info_json(&body)
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    use super::*;

    const INFO: &str = r#"{"vars":{"sv_enforceGameBuild":"3751","sv_defaultGameBuild":"3889","sv_pureLevel":"1","sv_poolSizesIncrease":"{\"FragmentStore\":30000}"}}"#;

    fn serve(reply: String) -> Option<ServerInfo> {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = listener.local_addr().unwrap().to_string();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream.set_read_timeout(Some(TIMEOUT)).unwrap();
            let mut reader = BufReader::new(&stream);
            let mut request = String::new();
            while !request.ends_with("\r\n\r\n") {
                assert_ne!(reader.read_line(&mut request).unwrap(), 0);
            }
            assert!(request.starts_with("GET /info.json HTTP/1.1\r\n"));
            assert!(request
                .to_ascii_lowercase()
                .contains("\r\nuser-agent: citizenfx/1\r\n"));
            let _ = stream.write_all(reply.as_bytes());
            listener
        });
        let result = fetch(&endpoint);
        let listener = server.join().unwrap();
        listener.set_nonblocking(true).unwrap();
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
        result
    }

    fn chunked(body: &str) -> String {
        let (first, rest) = body.split_at(5);
        format!("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\n{first}\r\n{:x}\r\n{rest}\r\n0\r\n\r\n", rest.len())
    }

    #[test]
    fn reads_chunked_info_up_to_the_limit() {
        let body = INFO.to_owned() + &" ".repeat(LIMIT - INFO.len());
        assert!(serve(chunked(&body)).unwrap().settings.is_some());
        assert!(serve(chunked(&(body + " "))).unwrap().settings.is_none());
    }

    #[test]
    fn rejects_incomplete_bodies_even_if_the_json_is_valid() {
        let reply = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{INFO}",
            INFO.len() + 1
        );
        assert!(serve(reply).unwrap().settings.is_none());
        let incomplete = chunked(INFO);
        let reply = incomplete.strip_suffix("0\r\n\r\n").unwrap().to_string();
        assert!(serve(reply).unwrap().settings.is_none());
    }

    #[test]
    fn ignores_error_pages_and_does_not_follow_redirects() {
        for status in ["302 Found", "503 Service Unavailable"] {
            let reply = format!(
                "HTTP/1.1 {status}\r\nLocation: /other\r\nContent-Length: {}\r\n\r\n{INFO}",
                INFO.len()
            );
            assert!(serve(reply).is_none());
        }
    }
}
