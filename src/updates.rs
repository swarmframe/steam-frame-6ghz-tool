use semver::Version;
use serde::Deserialize;
use std::{
    io::{self, Write},
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};
use ureq::{Agent, tls::{RootCerts, TlsConfig, TlsProvider}};

pub(crate) const REPOSITORY_URL: &str = "https://github.com/swarmframe/steam-frame-6ghz-tool";
pub(crate) const RELEASES_URL: &str = "https://github.com/swarmframe/steam-frame-6ghz-tool/releases";
pub(crate) const WORKER_ARG: &str = "--update-check-worker";

const RELEASE_API: &str = "https://api.github.com/repos/swarmframe/steam-frame-6ghz-tool/releases/latest";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(4);
const WORKER_TIMEOUT: Duration = Duration::from_secs(6);
const MAX_BODY: u64 = 256 * 1024;
const CURRENT: &[u8] = b"current";
const AVAILABLE: &[u8] = b"available";

#[derive(Default)]
pub(crate) enum Check {
    #[default]
    Idle,
    Checking(Receiver<Option<bool>>),
    Failed,
    Current,
    Available,
}

impl Check {
    pub(crate) fn start(&mut self) {
        if !matches!(self, Self::Idle | Self::Failed) {
            return;
        }
        let (send, receive) = mpsc::channel();
        *self = match thread::Builder::new().name("update-check".into()).spawn(move || {
            let _ = send.send(check_in_worker());
        }) {
            Ok(_) => Self::Checking(receive),
            Err(_) => Self::Failed,
        };
    }

    pub(crate) fn poll(&mut self) -> bool {
        let Self::Checking(receive) = self else { return false };
        *self = match receive.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Ok(Some(true)) => Self::Available,
            Ok(Some(false)) => Self::Current,
            Ok(None) | Err(TryRecvError::Disconnected) => Self::Failed,
        };
        true
    }
}

fn check_in_worker() -> Option<bool> {
    let deadline = Instant::now() + WORKER_TIMEOUT;
    let exe = crate::worker_executable().ok()?;
    // The supervisor can terminate a worker even if OS DNS or TLS calls never return.
    let output = crate::windows_process::Process::spawn(&exe, &[WORKER_ARG], &[], false)
        .ok()?.capture(deadline, (32, 1024)).ok()?;
    match (output.code, output.stdout.as_slice()) {
        (0, AVAILABLE) => Some(true),
        (0, CURRENT) => Some(false),
        _ => None,
    }
}

pub(crate) fn worker() -> Result<(), Box<dyn std::error::Error>> {
    // A restricted host Job may prevent a private kill-on-close Job. Keep a
    // deadline in the worker as well, including if the GUI has already exited.
    thread::Builder::new().name("update-watchdog".into()).spawn(|| {
        thread::sleep(WORKER_TIMEOUT);
        std::process::exit(1);
    })?;
    let agent = Agent::config_builder()
        .https_only(true)
        .max_redirects(0)
        .timeout_connect(Some(Duration::from_secs(2)))
        .timeout_global(Some(REQUEST_TIMEOUT))
        .tls_config(TlsConfig::builder()
            .provider(TlsProvider::NativeTls)
            .root_certs(RootCerts::PlatformVerifier)
            .build())
        .build().new_agent();
    let available = query_latest(&agent, RELEASE_API, env!("CARGO_PKG_VERSION"))?;
    let mut stdout = io::stdout().lock();
    stdout.write_all(if available { AVAILABLE } else { CURRENT })?;
    stdout.flush()?;
    Ok(())
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
}

fn query_latest(agent: &Agent, url: &str, installed: &str) -> Result<bool, Box<dyn std::error::Error>> {
    let mut response = agent.get(url)
        .header("User-Agent", concat!("steam-frame-6ghz-tool/", env!("CARGO_PKG_VERSION")))
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2026-03-10")
        .call()?;
    if response.status() != 200 {
        return Err(io::Error::other("unexpected release response status").into());
    }
    let bytes = response.body_mut().with_config().limit(MAX_BODY).read_to_vec()?;
    let Release { tag_name } = serde_json::from_slice(&bytes)?;
    let release = Version::parse(tag_name.strip_prefix('v').unwrap_or(&tag_name))?;
    let installed = Version::parse(installed)?;
    Ok(release.cmp_precedence(&installed).is_gt())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::{BufRead, BufReader}, net::{TcpListener, TcpStream}};

    fn query_fixture(
        respond: impl FnOnce(TcpStream) + Send + 'static,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/releases/latest", listener.local_addr().unwrap());
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
            let mut request = BufReader::new(stream);
            let mut line = String::new();
            request.read_line(&mut line).unwrap();
            assert!(line.starts_with("GET /releases/latest "));
            loop {
                line.clear();
                if request.read_line(&mut line).unwrap() == 0 || line == "\r\n" { break; }
            }
            respond(request.into_inner());
        });
        let client = Agent::config_builder().proxy(None).max_redirects(0)
            .timeout_global(Some(Duration::from_millis(500))).build().new_agent();
        let result = query_latest(&client, &url, "0.6.7");
        server.join().unwrap();
        result
    }

    fn release_fixture(status: &'static str, body: String) -> Result<bool, Box<dyn std::error::Error>> {
        query_fixture(move |mut stream| {
            let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        })
    }

    #[test]
    fn compares_release_tags_by_semver_precedence() {
        for (tag, newer) in [("v0.10.0", true), ("v0.6.6", false), ("v0.6.7+build", false), ("0.6.7-rc.1", false)] {
            assert_eq!(release_fixture("200 OK", format!(r#"{{"tag_name":"{tag}"}}"#)).unwrap(), newer);
        }
        assert!(release_fixture("200 OK", r#"{"tag_name":"invalid"}"#.into()).is_err());
    }

    #[test]
    fn rejects_http_errors_redirects_and_oversize_bodies() {
        let release = r#"{"tag_name":"v0.7.0"}"#;
        assert!(release_fixture("403 Forbidden", release.into()).is_err());
        let redirect = query_fixture(|mut stream| {
            stream.write_all(b"HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/\r\nContent-Length: 0\r\n\r\n").unwrap();
        });
        assert_eq!(redirect.unwrap_err().to_string(), "unexpected release response status");
        assert!(release_fixture("200 OK", format!("{release}{}", " ".repeat(MAX_BODY as usize))).is_err());
    }

    #[test]
    fn times_out_while_waiting_for_release_body() {
        let result = query_fixture(|mut stream| {
            stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 24\r\n\r\n{").unwrap();
            thread::sleep(Duration::from_millis(750));
        });
        assert!(matches!(result.unwrap_err().downcast_ref::<ureq::Error>(), Some(ureq::Error::Timeout(_))));
    }

    #[test]
    fn an_in_flight_check_cannot_be_restarted_and_worker_loss_is_a_failure() {
        let (send, receive) = mpsc::channel();
        let mut check = Check::Checking(receive);
        check.start();
        assert!(!check.poll());
        drop(send);
        assert!(check.poll());
        assert!(matches!(check, Check::Failed));
    }
}
