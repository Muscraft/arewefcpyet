//! Text formatting shared by every page.

use fcp_model::IssueRef;
use jiff::{SignedDuration, Timestamp};

/// `17 Dec 2021`
pub(crate) fn date(t: Timestamp) -> String {
    t.strftime("%-d %b %Y").to_string()
}

/// `Dec 17`
pub(crate) fn short_date(t: Timestamp) -> String {
    t.strftime("%b %-d").to_string()
}

/// `15 Dec 2026, 13:53 UTC`
pub(crate) fn date_time(t: Timestamp) -> String {
    t.strftime("%-d %b %Y, %H:%M UTC").to_string()
}

/// Whole days from `from` to `to`, rounded down.
pub(crate) fn days(from: Timestamp, to: Timestamp) -> i64 {
    to.duration_since(from).as_secs() / SignedDuration::from_hours(24).as_secs()
}

/// `1,822`
pub(crate) fn thousands(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

pub(crate) fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// `rust#91759` for rust-lang repositories, `owner/repo#n` otherwise.
pub(crate) fn short_issue(id: &IssueRef) -> String {
    let repo = id.repo.as_str();
    let name = repo.strip_prefix("rust-lang/").unwrap_or(repo);
    format!("{name}#{}", id.number)
}

pub(crate) fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// Escapes an issue title, rendering `backticked` spans as code like GitHub does.
pub(crate) fn title_html(title: &str) -> String {
    let parts: Vec<&str> = title.split('`').collect();
    if parts.len().is_multiple_of(2) {
        // An unpaired backtick; show the title as written.
        return esc(title);
    }
    parts
        .iter()
        .enumerate()
        .map(|(i, p)| {
            if i % 2 == 1 {
                format!("<code>{}</code>", esc(p))
            } else {
                esc(p)
            }
        })
        .collect()
}
