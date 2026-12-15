//! The collector's record of one issue, which ingest works from.
//! Keeping these lets rule changes apply to all history without refetching.

use fcp_model::{CommentId, IssueKind, IssueState, Login, Repo};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssueSnapshot {
    pub repo: Repo,
    pub number: u64,
    pub title: String,
    pub kind: IssueKind,
    pub state: IssueState,
    pub author: Login,
    pub created_at: Timestamp,
    pub closed_at: Option<Timestamp>,
    pub labels: Vec<String>,
    /// rfcbot's comments and comments that mention it.
    /// Other comments carry nothing ingest reads.
    pub comments: Vec<CommentSnapshot>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommentSnapshot {
    pub id: CommentId,
    pub author: Login,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    /// With `\r\n` normalized to `\n`.
    pub body: String,
}

/// Whether a comment carries anything ingest reads,
/// and so belongs in a snapshot.
pub fn is_relevant(author: &str, body: &str) -> bool {
    crate::bot::is_bot(author) || crate::command::MENTIONS.iter().any(|m| body.contains(m))
}
