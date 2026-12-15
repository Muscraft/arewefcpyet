//! Atom feeds of what happens to FCPs: one for the site and one per team.

use askama::Template;
use fcp_model::analysis::Index;
use fcp_model::{ConcernState, Dataset, Fcp, Login, TransitionKind};
use jiff::Timestamp;

use crate::Page;
use crate::fmt::short_issue;
use crate::pages::{fcp_path, team_path};

/// Entries per feed; readers poll far more often than this many events happen.
const ENTRIES: usize = 50;

#[derive(Template)]
#[template(path = "feed.xml", escape = "html")]
struct Feed<'a> {
    /// The feed's own URL, which also serves as its ID.
    url: String,
    title: String,
    page: String,
    updated: Timestamp,
    entries: Vec<&'a Entry<'a>>,
}

struct Entry<'a> {
    fcp: &'a Fcp,
    at: Timestamp,
    /// Built from the FCP's status comment and the event,
    /// so a rebuild from the same facts keeps every ID.
    id: String,
    title: String,
    link: String,
    author: Option<String>,
    summary: String,
}

/// The site feed at `feed.xml`, then one per team beside its page.
///
/// `base` is the site's absolute URL, ending in `/`:
/// feed readers need absolute links and IDs.
pub(crate) fn render(data: &Dataset, base: &str) -> anyhow::Result<Vec<Page>> {
    let ix = Index::new(data);
    let mut entries: Vec<Entry<'_>> = data
        .fcps
        .iter()
        .flat_map(|f| entries(&ix, base, f))
        .collect();
    entries.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.id.cmp(&b.id)));

    let mut pages = vec![feed(
        data,
        base,
        "feed.xml",
        "Are we FCP yet?".to_owned(),
        "index.html",
        entries.iter().take(ENTRIES).collect(),
    )?];
    for team in &data.teams {
        let page = team_path(team.label.as_str());
        let path = page.replace(".html", ".xml");
        let mine = entries
            .iter()
            .filter(|e| e.fcp.teams.contains(&team.label))
            .take(ENTRIES)
            .collect();
        let title = format!("{} FCPs", team.name);
        pages.push(feed(data, base, &path, title, &page, mine)?);
    }
    Ok(pages)
}

fn feed(
    data: &Dataset,
    base: &str,
    path: &str,
    title: String,
    page: &str,
    entries: Vec<&Entry<'_>>,
) -> anyhow::Result<Page> {
    let feed = Feed {
        url: format!("{base}{path}"),
        title,
        page: format!("{base}{page}"),
        // The newest event rather than the build time,
        // so an unchanged feed stays byte-for-byte the same.
        updated: entries.first().map_or(data.as_of, |e| e.at),
        entries,
    };
    Ok(Page {
        path: path.to_owned(),
        content: feed.render()?.into_bytes(),
    })
}

fn entries<'a>(ix: &Index<'_>, base: &str, fcp: &'a Fcp) -> Vec<Entry<'a>> {
    let link = format!("{base}{}", fcp_path(&fcp.issue));
    let title = ix.issue(&fcp.issue).map_or("", |i| i.title.as_str());
    let teams: Vec<&str> = fcp
        .teams
        .iter()
        .map(|t| ix.team(t.as_str()).map_or(t.as_str(), |t| t.name.as_str()))
        .collect();
    let summary = match teams.as_slice() {
        [] => short_issue(&fcp.issue),
        _ => format!("{} · {}", short_issue(&fcp.issue), teams.join(", ")),
    };
    let to = fcp.disposition.as_str();

    let mut out = Vec::new();
    let mut push = |at: Timestamp, key: String, what: String, by: Option<&Login>| {
        out.push(Entry {
            fcp,
            at,
            id: format!("{link}#{}-{key}", fcp.status_comment),
            title: format!("{what}: {title}"),
            link: link.clone(),
            author: by.map(ToString::to_string),
            summary: summary.clone(),
        });
    };
    push(
        fcp.proposed_at,
        "proposed".to_owned(),
        format!("Proposed to {to}"),
        Some(&fcp.initiator),
    );
    for c in &fcp.concerns {
        let key = slug(&c.name);
        if let Some(raised) = &c.raised {
            push(
                raised.at,
                format!("raised-{key}"),
                format!("Concern \"{}\" raised", c.name),
                Some(&raised.by),
            );
        }
        if let ConcernState::Resolved {
            resolution: Some(resolved),
        } = &c.state
        {
            push(
                resolved.at,
                format!("resolved-{key}"),
                format!("Concern \"{}\" resolved", c.name),
                Some(&resolved.by),
            );
        }
    }
    for t in &fcp.transitions {
        let (key, what, by) = match &t.kind {
            TransitionKind::Started => ("started", format!("Entered FCP to {to}"), None),
            TransitionKind::Reverted { concern } => (
                "reverted",
                format!("Back to review over \"{concern}\""),
                None,
            ),
            TransitionKind::Finished => ("finished", format!("FCP finished, to {to}"), None),
            TransitionKind::Cancelled { by } => {
                ("cancelled", "Proposal cancelled".to_owned(), Some(by))
            }
            TransitionKind::IssueClosed => (
                "closed",
                "Issue closed before the FCP finished".to_owned(),
                None,
            ),
        };
        push(t.at, format!("{key}-{}", t.at.as_second()), what, by);
    }
    out
}

/// Percent-encodes a concern name for an ID's fragment,
/// keeping distinct names distinct, as `a b` and `a_b` are.
fn slug(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for b in name.bytes() {
        if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
