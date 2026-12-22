// SPDX-License-Identifier: GPL-3.0-only
//! Looking for a newer version among the project's public releases.
//!
//! This is the only request the program makes. It is made when the user asks for it, or at
//! start if they chose that; it says nothing about the user or their projects. The answer
//! comes from outside, so links in it are followed only to the project's own release pages.
//!
//! Nothing is installed from here: the window opens the page of the release.
// TODO(TopNots): install a signed update from the program (needed for 1.0).

use semver::Version;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

const RELEASES: &str = "https://api.github.com/repos/j4sm1num/mish-effects/releases?per_page=30";
/// Where releases are read about and downloaded.
pub const PAGE: &str = "https://github.com/j4sm1num/mish-effects/releases";
/// The whole request, from the name lookup to the last byte.
const LIMIT: Duration = Duration::from_secs(15);
const MAX_ANSWER: u64 = 4 * 1024 * 1024;
/// Characters of one release's notes that are shown.
const MAX_NOTES: usize = 20_000;

/// When to look for updates. There is no default: the first run asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Only when asked to.
    Manual,
    /// Every time the program starts.
    AtStart,
}

/// A version newer than this one.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: Version,
    /// What changed, as Markdown.
    pub notes: String,
    pub page: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Problem {
    /// No answer, with the reason for the curious.
    NoConnection(String),
    /// The server wants fewer requests from this address.
    TooMany,
    BadAnswer(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Unknown,
    Checking,
    Newest,
    /// Newer versions, the newest first; never empty.
    Found(Vec<Release>),
    Failed(Problem),
}

#[derive(Debug)]
pub struct Updates {
    url: String,
    ctx: egui::Context,
    state: State,
    rx: Option<Receiver<State>>,
}

/// The version of this build.
pub fn current() -> Version {
    // Cargo accepts only versions that parse.
    Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or(Version::new(0, 0, 0))
}

impl Updates {
    pub fn new(ctx: egui::Context) -> Updates {
        Updates {
            url: RELEASES.to_owned(),
            ctx,
            state: State::Unknown,
            rx: None,
        }
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    /// The newest version, if it is newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        match &self.state {
            State::Found(list) => list.first(),
            _ => None,
        }
    }

    /// Ask in the background; a check under way is not started again.
    pub fn check(&mut self) {
        if self.rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let (url, ctx) = (self.url.clone(), self.ctx.clone());
        // Not waited for when the window closes: it touches nothing that is torn down.
        let started = std::thread::Builder::new()
            .name("updates".into())
            .spawn(move || {
                let state = match ask(&url).and_then(|text| newer_than(&current(), &text)) {
                    Ok(list) if list.is_empty() => State::Newest,
                    Ok(list) => State::Found(list),
                    Err(p) => State::Failed(p),
                };
                let _ = tx.send(state);
                ctx.request_repaint();
            });
        match started {
            Ok(_) => {
                self.rx = Some(rx);
                self.state = State::Checking;
            }
            Err(e) => self.state = State::Failed(Problem::NoConnection(e.to_string())),
        }
    }

    /// Take the answer if it has come.
    pub fn poll(&mut self) {
        let Some(rx) = &self.rx else { return };
        match rx.try_recv() {
            Ok(state) => self.state = state,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.state = State::Failed(Problem::NoConnection(String::new()));
            }
        }
        self.rx = None;
    }

    #[cfg(test)]
    pub fn use_server(&mut self, url: String) {
        self.url = url;
    }
}

fn ask(url: &str) -> Result<String, Problem> {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    let tls = TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .root_certs(RootCerts::PlatformVerifier)
        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
        .build();
    ureq::get(url)
        .config()
        .tls_config(tls)
        // A redirect must not lead to an unprotected address either.
        .https_only(url.starts_with("https:"))
        .timeout_global(Some(LIMIT))
        .build()
        .header("Accept", "application/vnd.github+json")
        .call()
        .and_then(|mut r| {
            r.body_mut()
                .with_config()
                .limit(MAX_ANSWER)
                .read_to_string()
        })
        .map_err(|e| match e {
            ureq::Error::StatusCode(403 | 429) => Problem::TooMany,
            ureq::Error::StatusCode(_) | ureq::Error::BodyExceedsLimit(_) => {
                Problem::BadAnswer(e.to_string())
            }
            e => Problem::NoConnection(e.to_string()),
        })
}

/// Releases in the answer that are newer than `current`, the newest first. Drafts and tags
/// that are not versions are passed over; trial versions are offered only to trial versions.
fn newer_than(current: &Version, answer: &str) -> Result<Vec<Release>, Problem> {
    #[derive(Deserialize)]
    struct Entry {
        tag_name: String,
        #[serde(default)]
        html_url: String,
        #[serde(default)]
        body: Option<String>,
        #[serde(default)]
        draft: bool,
        #[serde(default)]
        prerelease: bool,
    }
    let list: Vec<Entry> =
        serde_json::from_str(answer).map_err(|e| Problem::BadAnswer(e.to_string()))?;
    let mut out: Vec<Release> = list
        .into_iter()
        .filter(|e| !e.draft)
        .filter_map(|e| {
            let tag = e.tag_name.strip_prefix('v').unwrap_or(&e.tag_name);
            let version = Version::parse(tag).ok()?;
            let trial = e.prerelease || !version.pre.is_empty();
            if version <= *current || (trial && current.pre.is_empty()) {
                return None;
            }
            let ours = e.html_url.starts_with(&format!("{PAGE}/"));
            Some(Release {
                version,
                notes: e.body.unwrap_or_default().chars().take(MAX_NOTES).collect(),
                page: if ours { e.html_url } else { PAGE.to_owned() },
            })
        })
        .collect();
    out.sort_by(|a, b| b.version.cmp(&a.version));
    Ok(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::{Read, Write};

    /// A server on this computer that gives one answer and counts nothing else.
    pub(crate) fn server(status: &str, body: &str) -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").expect("port");
        let at = l.local_addr().expect("address");
        let answer = format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        std::thread::spawn(move || {
            if let Ok((mut s, _)) = l.accept() {
                // The request ends with an empty line.
                let (mut got, mut buf) = (Vec::new(), [0u8; 1024]);
                while !got.windows(4).any(|w| w == b"\r\n\r\n") {
                    match s.read(&mut buf) {
                        Ok(n) if n > 0 => got.extend_from_slice(&buf[..n]),
                        _ => return,
                    }
                }
                let _ = s.write_all(answer.as_bytes());
            }
        });
        format!("http://{at}/releases")
    }

    fn v(s: &str) -> Version {
        Version::parse(s).expect("version")
    }

    fn versions(current: &str, answer: &str) -> Vec<String> {
        let list = newer_than(&v(current), answer).expect("list");
        list.iter().map(|r| r.version.to_string()).collect()
    }

    const LIST: &str = r#"[
        {"tag_name":"v0.2.0","body":"two"},
        {"tag_name":"v0.10.0","body":null},
        {"tag_name":"v0.11.0-beta.1","prerelease":true},
        {"tag_name":"v0.12.0","prerelease":true},
        {"tag_name":"v9.0.0","draft":true},
        {"tag_name":"nightly"},
        {"tag_name":"0.1.0"}
    ]"#;

    #[test]
    fn newer_versions_come_newest_first() {
        assert_eq!(versions("0.1.0", LIST), ["0.10.0", "0.2.0"]);
        assert_eq!(versions("0.0.0", LIST), ["0.10.0", "0.2.0", "0.1.0"]);
        assert!(versions("0.10.0", LIST).is_empty());
        assert!(versions("0.1.0", "[]").is_empty());
    }

    #[test]
    fn trial_versions_are_for_trial_versions() {
        let found = versions("0.11.0-alpha.1", LIST);
        assert_eq!(found, ["0.12.0", "0.11.0-beta.1"]);
    }

    #[test]
    fn links_lead_only_to_the_project() {
        let page = |url: &str| {
            let text = format!(r#"[{{"tag_name":"v1.0.0","html_url":"{url}"}}]"#);
            newer_than(&v("0.1.0"), &text).expect("list")[0]
                .page
                .clone()
        };
        let good = format!("{PAGE}/tag/v1.0.0");
        assert_eq!(page(&good), good);
        assert_eq!(page("https://example.com/releases/tag/v1.0.0"), PAGE);
        assert_eq!(page(&format!("{PAGE}.example.com/")), PAGE);
        assert_eq!(page("file:///C:/run.exe"), PAGE);
    }

    #[test]
    fn answers_and_failures_over_the_network() {
        assert_eq!(ask(&server("200 OK", LIST)).as_deref(), Ok(LIST));
        assert_eq!(ask(&server("403 Forbidden", "{}")), Err(Problem::TooMany));
        assert!(matches!(
            ask(&server("500 Oops", "")),
            Err(Problem::BadAnswer(_))
        ));
        // A port nobody listens on.
        let free = std::net::TcpListener::bind("127.0.0.1:0").expect("port");
        let url = format!("http://{}/", free.local_addr().expect("address"));
        drop(free);
        assert!(matches!(ask(&url), Err(Problem::NoConnection(_))));
        assert!(matches!(
            newer_than(&v("0.1.0"), "<html>"),
            Err(Problem::BadAnswer(_))
        ));
    }

    /// The real address: `cargo test -p mish-app real_releases -- --ignored`.
    #[test]
    #[ignore = "needs the internet"]
    fn real_releases_can_be_read() {
        let text = ask(RELEASES).expect("answer");
        newer_than(&current(), &text).expect("list");
    }
}
