use std::io::Write;
use std::time::Duration;

use gvmp_launcher_core::config::Config;
use gvmp_launcher_core::install::{CancelFlag, Transport, TransportError};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
const STALL_TIMEOUT: Duration = Duration::from_secs(45);
const MAX_REDIRECTS: usize = 5;
const MANIFEST_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_MANIFEST_BYTES: usize = 16 * 1024;

pub struct HttpTransport {
    client: reqwest::Client,
    config: Config,
}

impl HttpTransport {
    pub fn new(config: &Config, version: &str) -> Result<Self, reqwest::Error> {
        let allowed = config.clone();
        let policy = reqwest::redirect::Policy::custom(move |attempt| {
            if attempt.previous().len() >= MAX_REDIRECTS {
                attempt.error("too many redirects")
            } else if allowed.is_url_allowed(attempt.url().as_str()) {
                attempt.follow()
            } else {
                attempt.error("redirect target is not allowed")
            }
        });
        let client = reqwest::Client::builder()
            .https_only(true)
            .redirect(policy)
            .connect_timeout(CONNECT_TIMEOUT)
            .user_agent(format!("GVMP-Launcher/{version}"))
            .build()?;
        Ok(Self {
            client,
            config: config.clone(),
        })
    }

    async fn open(&self, url: &str) -> Result<reqwest::Response, TransportError> {
        if !self.config.is_url_allowed(url) {
            return Err(TransportError::HostNotAllowed);
        }
        let response = tokio::time::timeout(STALL_TIMEOUT, self.client.get(url).send())
            .await
            .map_err(|_| TransportError::Failed("timeout".to_string()))?
            .map_err(map_error)?;
        if !response.status().is_success() {
            return Err(TransportError::Failed(format!(
                "HTTP {}",
                response.status().as_u16()
            )));
        }
        Ok(response)
    }

    async fn next_chunk(
        response: &mut reqwest::Response,
    ) -> Result<Option<Vec<u8>>, TransportError> {
        let chunk = tokio::time::timeout(STALL_TIMEOUT, response.chunk())
            .await
            .map_err(|_| TransportError::Failed("timeout".to_string()))?
            .map_err(map_error)?;
        Ok(chunk.map(|bytes| bytes.to_vec()))
    }
}

fn map_error(error: reqwest::Error) -> TransportError {
    if error.is_redirect() {
        TransportError::HostNotAllowed
    } else {
        TransportError::Failed(error.without_url().to_string())
    }
}

impl Transport for HttpTransport {
    fn manifest(&self, url: &str, cancel: &CancelFlag) -> Result<Vec<u8>, TransportError> {
        tauri::async_runtime::block_on(async {
            tokio::time::timeout(MANIFEST_TIMEOUT, async {
                let mut response = self.open(url).await?;
                let mut bytes = Vec::new();
                while let Some(chunk) = Self::next_chunk(&mut response).await? {
                    if cancel.is_cancelled() {
                        return Err(TransportError::Cancelled);
                    }
                    if bytes.len() + chunk.len() > MAX_MANIFEST_BYTES {
                        return Err(TransportError::Failed("manifest too large".into()));
                    }
                    bytes.extend_from_slice(&chunk);
                }
                Ok(bytes)
            })
            .await
            .map_err(|_| TransportError::Failed("timeout".into()))?
        })
    }

    fn download(
        &self,
        url: &str,
        dest: &str,
        cancel: &CancelFlag,
        on_progress: &mut dyn FnMut(u64, Option<u64>),
    ) -> Result<(), TransportError> {
        tauri::async_runtime::block_on(async {
            let mut response = self.open(url).await?;
            let total = response.content_length();
            let mut file = std::fs::File::create(dest)
                .map_err(|error| TransportError::Failed(error.to_string()))?;
            let mut received = 0u64;
            on_progress(received, total);
            while let Some(chunk) = Self::next_chunk(&mut response).await? {
                if cancel.is_cancelled() {
                    return Err(TransportError::Cancelled);
                }
                file.write_all(&chunk)
                    .map_err(|error| TransportError::Failed(error.to_string()))?;
                received += chunk.len() as u64;
                on_progress(received, total);
            }
            file.flush()
                .map_err(|error| TransportError::Failed(error.to_string()))?;
            match total {
                Some(expected) if expected != received => {
                    Err(TransportError::Failed("incomplete download".to_string()))
                }
                _ => Ok(()),
            }
        })
    }
}
