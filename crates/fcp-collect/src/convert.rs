//! Conversions from upstream API responses into ingest's inputs.
//!
//! Only the fields read here are deserialized,
//! so unrelated changes to the upstream APIs cannot break a run.

use std::collections::BTreeMap;

use fcp_ingest::snapshot::{self, CommentSnapshot, IssueSnapshot};
use fcp_model::{CommentId, IssueKind, IssueState, Login, Person, Repo, Team};
use jiff::Timestamp;
use serde::Deserialize;

/// GitHub's name for a deleted account.
const GHOST: &str = "ghost";

/// A GitHub REST issue, which also represents pull requests.
#[derive(Debug, Deserialize)]
pub struct GhIssue {
    pub number: u64,
    pub title: String,
    pub state: String,
    pub user: Option<GhUser>,
    pub created_at: Timestamp,
    pub closed_at: Option<Timestamp>,
    pub labels: Vec<GhLabel>,
    pub pull_request: Option<GhPullRef>,
    /// `https://api.github.com/repos/<owner>/<name>`.
    ///
    /// Authoritative for where the issue lives now:
    /// after a transfer it differs from the repository it was requested from.
    pub repository_url: String,
}

#[derive(Debug, Deserialize)]
pub struct GhUser {
    pub login: String,
}

#[derive(Debug, Deserialize)]
pub struct GhLabel {
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct GhPullRef {
    pub merged_at: Option<Timestamp>,
}

#[derive(Debug, Deserialize)]
pub struct GhComment {
    pub id: u64,
    pub user: Option<GhUser>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    pub body: Option<String>,
}

impl GhIssue {
    pub fn repo(&self) -> Repo {
        let full = self
            .repository_url
            .rsplit_once("/repos/")
            .map_or(self.repository_url.as_str(), |(_, full)| full);
        Repo::new(full)
    }
}

fn login(user: Option<&GhUser>) -> Login {
    Login::new(user.map_or(GHOST, |u| u.login.as_str()))
}

/// Builds a snapshot from an issue and all of its comments,
/// keeping only the comments ingest reads.
pub fn snapshot(issue: &GhIssue, comments: &[GhComment]) -> IssueSnapshot {
    let state = match (&issue.pull_request, issue.state.as_str()) {
        (Some(GhPullRef { merged_at: Some(_) }), _) => IssueState::Merged,
        (_, "closed") => IssueState::Closed,
        _ => IssueState::Open,
    };
    let mut labels: Vec<String> = issue.labels.iter().map(|l| l.name.clone()).collect();
    labels.sort();

    let mut comments: Vec<CommentSnapshot> = comments
        .iter()
        .filter_map(|c| {
            let author = login(c.user.as_ref());
            let body = c.body.as_deref().unwrap_or_default();
            snapshot::is_relevant(author.as_str(), body).then(|| CommentSnapshot {
                id: CommentId(c.id),
                author,
                created_at: c.created_at,
                updated_at: c.updated_at,
                body: body.replace("\r\n", "\n"),
            })
        })
        .collect();
    comments.sort_by_key(|c| c.id);

    IssueSnapshot {
        repo: issue.repo(),
        number: issue.number,
        title: issue.title.clone(),
        kind: if issue.pull_request.is_some() {
            IssueKind::PullRequest
        } else {
            IssueKind::Issue
        },
        state,
        author: login(issue.user.as_ref()),
        created_at: issue.created_at,
        closed_at: issue.closed_at,
        labels,
        comments,
    }
}

/// `https://team-api.infra.rust-lang.org/v1/rfcbot.json`.
#[derive(Debug, Deserialize)]
pub struct RfcbotTeams {
    pub teams: BTreeMap<String, RfcbotTeam>,
}

#[derive(Debug, Deserialize)]
pub struct RfcbotTeam {
    pub name: String,
    pub ping: String,
    pub members: Vec<String>,
}

/// `https://team-api.infra.rust-lang.org/v1/people.json`.
///
/// Other fields, such as email addresses, are deliberately not read.
#[derive(Debug, Deserialize)]
pub struct People {
    pub people: BTreeMap<String, PersonEntry>,
}

#[derive(Debug, Deserialize)]
pub struct PersonEntry {
    pub name: Option<String>,
}

/// Teams sorted by label, members sorted case-insensitively.
pub fn teams(api: &RfcbotTeams) -> Vec<Team> {
    api.teams
        .iter()
        .map(|(label, t)| {
            let mut members: Vec<Login> = t.members.iter().map(Login::new).collect();
            members.sort_by_key(|m| m.as_str().to_ascii_lowercase());
            Team {
                label: label.as_str().into(),
                name: t.name.clone(),
                ping: t.ping.clone(),
                members,
                unlisted: false,
            }
        })
        .collect()
}

/// People sorted by login.
pub fn people(api: &People) -> Vec<Person> {
    api.people
        .iter()
        .map(|(login, p)| Person {
            login: login.as_str().into(),
            name: p.name.clone(),
        })
        .collect()
}
