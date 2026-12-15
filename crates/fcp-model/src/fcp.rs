use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::{CommentId, IssueRef, Login, TeamLabel};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Issue {
    #[serde(flatten)]
    pub id: IssueRef,
    pub title: String,
    pub kind: IssueKind,
    pub state: IssueState,
    pub author: Login,
    pub labels: Vec<String>,
    pub created_at: Timestamp,
    pub closed_at: Option<Timestamp>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IssueKind {
    Issue,
    PullRequest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IssueState {
    Open,
    Closed,
    Merged,
}

/// One FCP proposal.
///
/// An issue can have several over its life,
/// for example a merge proposal that is cancelled and later replaced by a close proposal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fcp {
    /// The comment rfcbot posts on proposal and keeps editing
    /// with checkboxes and concerns.
    /// It identifies the proposal.
    pub status_comment: CommentId,
    pub issue: IssueRef,
    pub disposition: Disposition,
    pub initiator: Login,
    /// The `@rfcbot fcp merge` comment, if it could be located.
    pub initiating_comment: Option<CommentId>,
    pub proposed_at: Timestamp,
    pub teams: Vec<TeamLabel>,
    pub teams_source: TeamsSource,
    /// Sign-offs as last written in the status comment.
    ///
    /// rfcbot stops editing the status comment once the FCP starts,
    /// so later box ticks are not reflected.
    pub reviews: Vec<Review>,
    pub concerns: Vec<Concern>,
    /// State changes after the proposal, oldest first.
    pub transitions: Vec<Transition>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Disposition {
    Merge,
    Close,
    Postpone,
}

impl Disposition {
    pub fn as_str(self) -> &'static str {
        match self {
            Disposition::Merge => "merge",
            Disposition::Close => "close",
            Disposition::Postpone => "postpone",
        }
    }
}

/// Where [`Fcp::teams`] came from.
///
/// rfcbot does not record the teams in its comments,
/// so they are recovered with decreasing confidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TeamsSource {
    /// Named in the proposing command, as in `@rfcbot fcp merge T-lang,T-libs`.
    Command,
    /// The issue's current team labels,
    /// which may have changed since the proposal.
    IssueLabels,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Review {
    pub reviewer: Login,
    pub approved: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Concern {
    pub name: String,
    /// The comment that raised it, if it could be located.
    pub raised: Option<Action>,
    #[serde(flatten)]
    pub state: ConcernState,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ConcernState {
    Active,
    /// `resolution` is `None` only when the resolving comment is gone.
    Resolved {
        resolution: Option<Action>,
    },
}

/// Something a person did, anchored to the comment that did it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Action {
    pub by: Login,
    pub at: Timestamp,
    pub comment: CommentId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Transition {
    pub at: Timestamp,
    #[serde(flatten)]
    pub kind: TransitionKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TransitionKind {
    /// Enough sign-offs and no active concern: the comment period began.
    Started,
    /// A concern raised during the comment period sent it back to review.
    ///
    /// rfcbot posts nothing when this happens;
    /// it is inferred from the concern's timing.
    Reverted {
        concern: String,
    },
    /// The comment period elapsed.
    Finished,
    Cancelled {
        by: Login,
    },
    /// The issue closed before the FCP concluded.
    ///
    /// rfcbot drops such proposals without saying so.
    IssueClosed,
}
