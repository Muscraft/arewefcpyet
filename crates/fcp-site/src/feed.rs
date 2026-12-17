//! Atom feeds of what happens to FCPs: one for the site, one per team, and one per person.

use askama::Template;
use fcp_model::analysis::Index;
use fcp_model::{ConcernState, Dataset, Fcp, Login, TransitionKind};
use jiff::Timestamp;

use crate::Page;
use crate::fmt::short_issue;
use crate::pages::{fcp_path, people, person_path, team_path};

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
    /// Stable across rebuilds: built from the status comment and the event.
    id: String,
    title: String,
    link: String,
    author: Option<String>,
    summary: String,
}

/// The site feed at `feed.xml`, then one per team and per person beside their pages.
/// `base` is the site's absolute URL, ending in `/`.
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
        "",
        entries.iter().take(ENTRIES).collect(),
    )?];
    for team in &data.teams {
        let page = team_path(team.label.as_str());
        let path = format!("{}.xml", page.trim_end_matches('/'));
        let mine = entries
            .iter()
            .filter(|e| e.fcp.teams.contains(&team.label))
            .take(ENTRIES)
            .collect();
        let title = format!("{} FCPs", team.name);
        pages.push(feed(data, base, &path, title, &page, mine)?);
    }
    for login in people(data) {
        let page = person_path(login.as_str());
        let path = format!("{}.xml", page.trim_end_matches('/'));
        let theirs = entries
            .iter()
            .filter(|e| involves(e.fcp, login))
            .take(ENTRIES)
            .collect();
        let name = ix
            .person(login.as_str())
            .and_then(|p| p.name.as_deref())
            .unwrap_or(login.as_str());
        let title = format!("FCPs for {name}");
        pages.push(feed(data, base, &path, title, &page, theirs)?);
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
        // Not the build time, so an unchanged feed stays byte-identical.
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
    // Keep the original Atom IDs so subscribers do not receive duplicate entries.
    let id = format!("{}.html", link.trim_end_matches('/'));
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
            id: format!("{id}#{}-{key}", fcp.status_comment),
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

/// Proposed it, or has a box to tick.
fn involves(fcp: &Fcp, login: &Login) -> bool {
    fcp.initiator == *login || fcp.reviews.iter().any(|r| r.reviewer == *login)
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
