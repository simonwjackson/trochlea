//! The real network.

use std::{sync::Arc, time::Duration};

use ureq::{Agent, tls::TlsConfig};

use crate::net::{Answer, Method, Net, NetTrouble, Request};

/// A page for a browser on a desktop. With an unknown name YouTube may send another page.
const BROWSER: &str = "Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0";
const AT_MOST: Duration = Duration::from_secs(25);
/// Finding the server and reaching it is quick, or there is no network.
const TO_REACH: Duration = Duration::from_secs(10);
/// A watch page has less than 2 MB. More than this is no answer of ours.
const LARGEST: u64 = 24 * 1024 * 1024;

#[derive(Debug)]
pub struct Http(Agent);

impl Http {
    #[must_use]
    pub fn new() -> Self {
        // Deprecated only because ring has no post-quantum keys. The other one needs CMake, and minutes on ARM.
        #[allow(deprecated)]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let settings = Agent::config_builder()
            .tls_config(
                TlsConfig::builder()
                    .unversioned_rustls_crypto_provider(provider)
                    .build(),
            )
            .timeout_global(Some(AT_MOST))
            .timeout_resolve(Some(TO_REACH))
            .timeout_connect(Some(TO_REACH))
            .max_redirects(0)
            .max_redirects_will_error(false)
            .http_status_as_error(false)
            .user_agent(BROWSER)
            .build();
        Self(settings.into())
    }
}

impl Default for Http {
    fn default() -> Self {
        Self::new()
    }
}

fn trouble(error: &ureq::Error) -> NetTrouble {
    use std::io::ErrorKind;
    match error {
        ureq::Error::HostNotFound
        | ureq::Error::ConnectionFailed
        | ureq::Error::Timeout(ureq::Timeout::Resolve | ureq::Timeout::Connect) => {
            NetTrouble::Offline
        }
        ureq::Error::Io(io) => match io.kind() {
            ErrorKind::NetworkUnreachable | ErrorKind::HostUnreachable | ErrorKind::NetworkDown => {
                NetTrouble::Offline
            }
            // Without a network the name is not found. The standard library has no kind for that, only these words.
            _ if io.to_string().contains("failed to lookup address") => NetTrouble::Offline,
            _ => NetTrouble::NoAnswer,
        },
        _ => NetTrouble::NoAnswer,
    }
}

impl Net for Http {
    fn send(&self, request: Request) -> Result<Answer, NetTrouble> {
        let mut call = ureq::http::Request::builder()
            .method(request.method.name())
            .uri(&request.url);
        for (name, value) in &request.headers {
            call = call.header(*name, value);
        }
        let sent = match request.method {
            Method::Post => call
                .body(request.body.unwrap_or_default())
                .map(|call| self.0.run(call)),
            Method::Get | Method::Head => call.body(()).map(|call| self.0.run(call)),
        };
        let mut answer = sent.map_err(|_| NetTrouble::NoAnswer)?.map_err(|error| {
            tracing::debug!(%error, "no answer");
            trouble(&error)
        })?;
        let body = answer
            .body_mut()
            .with_config()
            .limit(LARGEST)
            .read_to_vec()
            .map_err(|error| trouble(&error))?;
        let headers = answer
            .headers()
            .iter()
            .filter_map(|(name, value)| Some((name.to_string(), value.to_str().ok()?.to_owned())))
            .collect();
        Ok(Answer {
            status: answer.status().as_u16(),
            headers,
            body,
        })
    }
}
