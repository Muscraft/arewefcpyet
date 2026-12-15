//! A small blocking client for the parts of GitHub's REST API the collector needs.

use std::thread::sleep;
use std::time::Duration;

use anyhow::{Context as _, bail};
use fcp_model::Repo;
use jiff::Timestamp;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use ureq::Agent;
use ureq::config::RedirectAuthHeaders;
use ureq::http::HeaderMap;

use crate::convert::{GhComment, GhIssue};

const API: &str = "https://api.github.com";
/// GitHub requires a User-Agent; it need not identify anyone.
const USER_AGENT: &str = concat!("arewefcpyet/", env!("CARGO_PKG_VERSION"));
const MAX_ATTEMPTS: u32 = 5;
/// Waiting longer than this for a rate limit is better left to the next run.
const MAX_WAIT: Duration = Duration::from_secs(15 * 60);
/// Large tracking issues have long comment pages.
const MAX_BODY: u64 = 64 * 1024 * 1024;
/// GitHub search returns at most this many results per query.
pub const SEARCH_CAP: u64 = 1000;
/// The search API allows 30 requests a minute.
const SEARCH_SPACING: Duration = Duration::from_secs(2);

pub struct GitHub {
    agent: Agent,
    token: Option<String>,
}

/// GitHub's rate limit is spent for longer than a run should wait.
///
/// Every further request would fail the same way,
/// so callers stop instead of continuing.
#[derive(Debug)]
pub struct RateLimited(pub Duration);

impl std::fmt::Display for RateLimited {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "rate limited for another {} minutes",
            self.0.as_secs().div_ceil(60)
        )
    }
}

impl std::error::Error for RateLimited {}

/// One search query's matches.
pub struct SearchResult {
    /// Matches GitHub counted, which may exceed what it returns.
    pub total: u64,
    pub issues: Vec<(Repo, u64)>,
}

#[derive(Deserialize)]
struct SearchPage {
    total_count: u64,
    items: Vec<SearchItem>,
}

#[derive(Deserialize)]
struct SearchItem {
    number: u64,
    repository_url: String,
}

impl GitHub {
    pub fn new(token: Option<String>) -> Self {
        let agent = Agent::config_builder()
            .http_status_as_error(false)
            // A transferred issue redirects within api.github.com;
            // keep the token on that hop.
            .redirect_auth_headers(RedirectAuthHeaders::SameHost)
            .timeout_global(Some(Duration::from_secs(60)))
            .build()
            .into();
        Self { agent, token }
    }

    /// `None` when the issue is gone (deleted, or no longer visible).
    pub fn issue(&self, repo: &Repo, number: u64) -> anyhow::Result<Option<GhIssue>> {
        self.get_json(&format!("{API}/repos/{repo}/issues/{number}"))
    }

    /// Every comment, across all pages.
    pub fn comments(&self, repo: &Repo, number: u64) -> anyhow::Result<Vec<GhComment>> {
        let mut url = Some(format!(
            "{API}/repos/{repo}/issues/{number}/comments?per_page=100"
        ));
        let mut all = Vec::new();
        while let Some(u) = url {
            let Some((body, next)) = self.get(&u)? else {
                break;
            };
            let page: Vec<GhComment> =
                serde_json::from_str(&body).with_context(|| format!("decoding {u}"))?;
            all.extend(page);
            url = next;
        }
        Ok(all)
    }

    /// Issues and pull requests matching `query`, up to [`SEARCH_CAP`].
    pub fn search(&self, query: &str) -> anyhow::Result<SearchResult> {
        let mut url = Some(format!(
            "{API}/search/issues?per_page=100&q={}",
            encode(query)
        ));
        let mut total = 0;
        let mut issues = Vec::new();
        while let Some(u) = url {
            sleep(SEARCH_SPACING);
            let Some((body, next)) = self.get(&u)? else {
                bail!("search endpoint not found");
            };
            let page: SearchPage =
                serde_json::from_str(&body).with_context(|| format!("decoding {u}"))?;
            total = page.total_count;
            issues.extend(page.items.into_iter().map(|i| {
                let repo = i
                    .repository_url
                    .rsplit_once("/repos/")
                    .map_or(i.repository_url.as_str(), |(_, r)| r);
                (Repo::new(repo), i.number)
            }));
            url = next;
        }
        Ok(SearchResult { total, issues })
    }

    /// Fetches public JSON from any host, never sending the token.
    pub fn public_json<T: DeserializeOwned>(&self, url: &str) -> anyhow::Result<T> {
        self.get_json(url)?
            .with_context(|| format!("{url} not found"))
    }

    fn get_json<T: DeserializeOwned>(&self, url: &str) -> anyhow::Result<Option<T>> {
        let Some((body, _)) = self.get(url)? else {
            return Ok(None);
        };
        serde_json::from_str(&body)
            .map(Some)
            .with_context(|| format!("decoding {url}"))
    }

    /// One GET, retried through rate limits and server errors.
    ///
    /// Returns the body and the next page's URL,
    /// or `None` for 404 and 410.
    fn get(&self, url: &str) -> anyhow::Result<Option<(String, Option<String>)>> {
        let mut attempt = 0;
        loop {
            attempt += 1;
            let mut request = self
                .agent
                .get(url)
                .header("Accept", "application/vnd.github+json")
                .header("X-GitHub-Api-Version", "2022-11-28")
                .header("User-Agent", USER_AGENT);
            if let Some(token) = &self.token
                && url.starts_with(API)
            {
                request = request.header("Authorization", format!("Bearer {token}"));
            }
            let result = request.call().and_then(|mut response| {
                let status = response.status().as_u16();
                let headers = response.headers().clone();
                let body = response
                    .body_mut()
                    .with_config()
                    .limit(MAX_BODY)
                    .read_to_string()?;
                Ok((status, headers, body))
            });
            let (status, headers, body) = match result {
                Ok(r) => r,
                Err(e) if is_transient(&e) && attempt < MAX_ATTEMPTS => {
                    let wait = backoff(attempt);
                    eprintln!("{e} for {url}; retrying in {}s", wait.as_secs());
                    sleep(wait);
                    continue;
                }
                Err(e) => return Err(anyhow::Error::new(e).context(format!("GET {url}"))),
            };

            let retry_after = match status {
                200 => return Ok(Some((body, next_link(&headers)))),
                404 | 410 => return Ok(None),
                403 | 429 => rate_limit_wait(&headers, &body),
                500..=599 => Some(backoff(attempt)),
                _ => None,
            };
            match retry_after {
                Some(wait) if attempt < MAX_ATTEMPTS && wait <= MAX_WAIT => {
                    eprintln!("HTTP {status} for {url}; retrying in {}s", wait.as_secs());
                    sleep(wait);
                }
                Some(wait) if matches!(status, 403 | 429) => return Err(RateLimited(wait).into()),
                _ => bail!("GET {url}: HTTP {status}: {}", body.trim()),
            }
        }
    }
}

/// Network failures that a later attempt may not hit.
fn is_transient(e: &ureq::Error) -> bool {
    use ureq::Error::*;
    matches!(
        e,
        Io(_) | Timeout(_) | ConnectionFailed | HostNotFound | BodyStalled
    )
}

fn backoff(attempt: u32) -> Duration {
    Duration::from_secs(2u64.pow(attempt))
}

/// How long GitHub asks us to back off, if this is a rate limit at all.
fn rate_limit_wait(headers: &HeaderMap, body: &str) -> Option<Duration> {
    let header = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
    if let Some(secs) = header("retry-after").and_then(|v| v.parse().ok()) {
        return Some(Duration::from_secs(secs));
    }
    if header("x-ratelimit-remaining") == Some("0") {
        let reset: i64 = header("x-ratelimit-reset")?.parse().ok()?;
        let secs = reset - Timestamp::now().as_second() + 1;
        return Some(Duration::from_secs(secs.max(1) as u64));
    }
    // GitHub's guidance for secondary limits without headers: wait at least a minute.
    body.contains("secondary rate limit")
        .then(|| Duration::from_secs(60))
}

/// The `rel="next"` target of a `Link` header.
fn next_link(headers: &HeaderMap) -> Option<String> {
    let link = headers.get("link")?.to_str().ok()?;
    link.split(',').find_map(|part| {
        let (url, rel) = part.split_once(';')?;
        (rel.trim() == r#"rel="next""#).then(|| {
            url.trim()
                .trim_start_matches('<')
                .trim_end_matches('>')
                .to_owned()
        })
    })
}

/// Percent-encodes a query-string value.
fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use ureq::http::{HeaderMap, HeaderValue};

    use super::*;

    fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
        let mut map = HeaderMap::new();
        for (k, v) in pairs {
            map.insert(*k, HeaderValue::from_str(v).unwrap());
        }
        map
    }

    #[test]
    fn next_link_picks_rel_next() {
        let h = headers(&[(
            "link",
            r#"<https://api.github.com/repositories/1/issues/2/comments?per_page=100&page=2>; rel="next", <https://api.github.com/repositories/1/issues/2/comments?per_page=100&page=4>; rel="last""#,
        )]);
        assert_eq!(
            next_link(&h).as_deref(),
            Some("https://api.github.com/repositories/1/issues/2/comments?per_page=100&page=2")
        );
        let last_page = headers(&[(
            "link",
            r#"<https://api.github.com/x?page=1>; rel="prev", <https://api.github.com/x?page=1>; rel="first""#,
        )]);
        assert_eq!(next_link(&last_page), None);
        assert_eq!(next_link(&HeaderMap::new()), None);
    }

    #[test]
    fn encode_escapes_search_syntax() {
        assert_eq!(
            encode("org:rust-lang label:a,b updated:>=2026-12-14T10:00:00+00:00"),
            "org%3Arust-lang%20label%3Aa%2Cb%20updated%3A%3E%3D2026-12-14T10%3A00%3A00%2B00%3A00"
        );
    }

    #[test]
    fn rate_limit_wait_reads_github_signals() {
        assert_eq!(
            rate_limit_wait(&headers(&[("retry-after", "30")]), ""),
            Some(Duration::from_secs(30))
        );
        let reset = (Timestamp::now().as_second() + 120).to_string();
        let wait = rate_limit_wait(
            &headers(&[
                ("x-ratelimit-remaining", "0"),
                ("x-ratelimit-reset", &reset),
            ]),
            "",
        )
        .unwrap();
        assert!((119..=122).contains(&wait.as_secs()), "{wait:?}");
        assert_eq!(
            rate_limit_wait(
                &HeaderMap::new(),
                "You have exceeded a secondary rate limit."
            ),
            Some(Duration::from_secs(60))
        );
        // A plain 403, such as a private repository, is not worth retrying.
        assert_eq!(
            rate_limit_wait(&headers(&[("x-ratelimit-remaining", "4999")]), "Forbidden"),
            None
        );
    }
}
