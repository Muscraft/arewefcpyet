//! Reconstruction of one issue's FCPs from its comments.

use std::fmt;

use fcp_model::{
    Action, CommentId, Concern, ConcernState, Fcp, Issue, IssueRef, IssueState, Team, TeamLabel,
    TeamsSource, Transition, TransitionKind,
};

use crate::bot::{self, BotComment, ListedConcern, ListedConcernState, Proposal};
use crate::command::{self, Command};
use crate::snapshot::{CommentSnapshot, IssueSnapshot};

/// Labels rfcbot manages through an FCP's life.
const FCP_LABELS: &[&str] = &[
    "proposed-final-comment-period",
    "final-comment-period",
    "finished-final-comment-period",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assembled {
    pub issue: Issue,
    pub fcps: Vec<Fcp>,
    pub warnings: Vec<Warning>,
}

/// Something in the comments that ingest could not make sense of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    pub issue: IssueRef,
    pub comment: Option<CommentId>,
    pub kind: WarningKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WarningKind {
    /// A started or finished notice for no known proposal.
    OrphanNotice,
    /// A cancel notice with no proposal before it.
    OrphanCancel,
    /// The proposing command named a team rfcbot does not know (any more).
    UnknownTeam(String),
    /// The issue carries FCP labels, but rfcbot never proposed on it.
    LabelWithoutProposal,
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.comment {
            Some(id) => write!(f, "{}", self.issue.comment_url(id))?,
            None => write!(f, "{}", self.issue)?,
        }
        match &self.kind {
            WarningKind::OrphanNotice => write!(f, ": notice for no known proposal"),
            WarningKind::OrphanCancel => write!(f, ": cancel with no proposal"),
            WarningKind::UnknownTeam(team) => write!(f, ": unknown team `{team}`"),
            WarningKind::LabelWithoutProposal => write!(f, ": FCP label without proposal"),
        }
    }
}

/// Reconstructs the FCPs of one issue.
///
/// `teams` is rfcbot's current team list,
/// used to resolve the teams an FCP was proposed for.
pub fn assemble(snapshot: &IssueSnapshot, teams: &[Team]) -> Assembled {
    let issue = Issue {
        id: IssueRef {
            repo: snapshot.repo.clone(),
            number: snapshot.number,
        },
        title: snapshot.title.clone(),
        kind: snapshot.kind,
        state: snapshot.state,
        author: snapshot.author.clone(),
        labels: snapshot.labels.clone(),
        created_at: snapshot.created_at,
        closed_at: snapshot.closed_at,
    };

    let mut comments: Vec<&CommentSnapshot> = snapshot.comments.iter().collect();
    comments.sort_by_key(|c| c.id);

    let mut cx = Context {
        issue: &issue,
        teams,
        comments: &comments,
        warnings: Vec::new(),
    };
    let mut fcps: Vec<Fcp> = Vec::new();

    for (pos, comment) in comments.iter().enumerate() {
        if !bot::is_bot(comment.author.as_str()) {
            continue;
        }
        let at = comment.created_at;
        match bot::parse(&comment.body) {
            BotComment::Proposal(p) => fcps.push(cx.proposal(pos, p)),
            BotComment::Started { status_comment } => {
                cx.notice(
                    &mut fcps,
                    comment.id,
                    status_comment,
                    at,
                    TransitionKind::Started,
                );
            }
            BotComment::Finished { status_comment, .. } => {
                cx.notice(
                    &mut fcps,
                    comment.id,
                    status_comment,
                    at,
                    TransitionKind::Finished,
                );
            }
            BotComment::Cancelled { by } => match fcps.last_mut() {
                // rfcbot keeps one proposal per issue,
                // and `cancel` deletes it even after it finished,
                // only to make room for a new proposal.
                // A finished FCP's decision stands.
                Some(fcp) if fcp.status().is_live() => fcp.transitions.push(Transition {
                    at,
                    kind: TransitionKind::Cancelled { by },
                }),
                Some(_) => {}
                None => cx.warn(Some(comment.id), WarningKind::OrphanCancel),
            },
            BotComment::Other => {}
        }
    }

    for fcp in &mut fcps {
        infer_reversions(fcp);
        if issue.state != IssueState::Open
            && fcp.status().is_live()
            && let Some(at) = issue.closed_at
        {
            fcp.transitions.push(Transition {
                at,
                kind: TransitionKind::IssueClosed,
            });
        }
        fcp.transitions.sort_by_key(|t| t.at);
    }

    if fcps.is_empty()
        && issue
            .labels
            .iter()
            .any(|l| FCP_LABELS.contains(&l.as_str()))
    {
        cx.warn(None, WarningKind::LabelWithoutProposal);
    }

    let warnings = cx.warnings;
    Assembled {
        issue,
        fcps,
        warnings,
    }
}

struct Context<'a> {
    issue: &'a Issue,
    teams: &'a [Team],
    /// Sorted by id, which is creation order.
    comments: &'a [&'a CommentSnapshot],
    warnings: Vec<Warning>,
}

impl Context<'_> {
    fn warn(&mut self, comment: Option<CommentId>, kind: WarningKind) {
        self.warnings.push(Warning {
            issue: self.issue.id.clone(),
            comment,
            kind,
        });
    }

    fn action(&self, id: CommentId) -> Option<Action> {
        let pos = self.comments.binary_search_by_key(&id, |c| c.id).ok()?;
        Some(action_of(self.comments[pos]))
    }

    fn proposal(&mut self, pos: usize, p: Proposal) -> Fcp {
        let status = self.comments[pos];
        // The proposing command is the initiator's latest one before the status comment.
        // Earlier ones may belong to a previous proposal or have been rejected.
        let initiating = self.comments[..pos]
            .iter()
            .rev()
            .filter(|c| c.author == p.initiator)
            .find_map(|c| {
                command::parse_all(&c.body)
                    .into_iter()
                    .rev()
                    .find_map(|cmd| match cmd {
                        Command::Propose { teams, .. } => Some((c.id, teams)),
                        _ => None,
                    })
            });

        let (teams, teams_source) = self.resolve_teams(initiating.as_ref());
        // A concern can be raised in the same comment as the proposal,
        // which is older than the status comment.
        let window_start = initiating.as_ref().map_or(status.id, |(id, _)| *id);
        let concerns = p
            .concerns
            .into_iter()
            .map(|c| self.concern(c, window_start))
            .collect();

        Fcp {
            status_comment: status.id,
            issue: self.issue.id.clone(),
            disposition: p.disposition,
            initiator: p.initiator,
            initiating_comment: initiating.map(|(id, _)| id),
            proposed_at: status.created_at,
            teams,
            teams_source,
            reviews: p.reviews,
            concerns,
            transitions: Vec::new(),
        }
    }

    fn resolve_teams(
        &mut self,
        initiating: Option<&(CommentId, Vec<String>)>,
    ) -> (Vec<TeamLabel>, TeamsSource) {
        if let Some((comment, args)) = initiating
            && !args.is_empty()
        {
            let mut labels = Vec::new();
            for arg in args {
                match match_team(self.teams, arg) {
                    Some(team) if !labels.contains(&team.label) => labels.push(team.label.clone()),
                    Some(_) => {}
                    None => self.warn(Some(*comment), WarningKind::UnknownTeam(arg.clone())),
                }
            }
            if !labels.is_empty() {
                return (labels, TeamsSource::Command);
            }
        }
        let labels: Vec<_> = self
            .teams
            .iter()
            .filter(|t| self.issue.labels.iter().any(|l| l == t.label.as_str()))
            .map(|t| t.label.clone())
            .collect();
        if labels.is_empty() {
            (labels, TeamsSource::Unknown)
        } else {
            (labels, TeamsSource::IssueLabels)
        }
    }

    fn concern(&self, listed: ListedConcern, window_start: CommentId) -> Concern {
        let (linked_raise, state) = match listed.state {
            ListedConcernState::Active { raised } => (raised, ConcernState::Active),
            ListedConcernState::Resolved { resolution } => (
                None,
                ConcernState::Resolved {
                    resolution: resolution.and_then(|id| self.action(id)),
                },
            ),
        };
        let raised = match linked_raise {
            Some(id) => self.action(id),
            None => self.find_raise(&listed.name, window_start, &state),
        };
        Concern {
            name: listed.name,
            raised,
            state,
        }
    }

    /// Locates the comment that raised a concern the status comment does not link.
    ///
    /// rfcbot ignores a repeated name and lets only the raiser resolve,
    /// so it is the resolver's first `concern <name>` before resolving.
    fn find_raise(
        &self,
        name: &str,
        window_start: CommentId,
        state: &ConcernState,
    ) -> Option<Action> {
        let resolution = match state {
            ConcernState::Resolved { resolution } => resolution.as_ref(),
            ConcernState::Active => None,
        };
        self.comments
            .iter()
            .filter(|c| c.id >= window_start)
            .take_while(|c| resolution.is_none_or(|r| c.id < r.comment))
            .filter(|c| resolution.is_none_or(|r| c.author == r.by))
            .find(|c| {
                command::parse_all(&c.body)
                    .iter()
                    .any(|cmd| matches!(cmd, Command::Concern(n) if n == name))
            })
            .map(|c| action_of(c))
    }

    fn notice(
        &mut self,
        fcps: &mut [Fcp],
        notice: CommentId,
        status_comment: Option<CommentId>,
        at: jiff::Timestamp,
        kind: TransitionKind,
    ) {
        // Notices link the status comment;
        // fall back to the latest proposal for any that do not.
        let target = match status_comment {
            Some(id) => fcps.iter_mut().find(|f| f.status_comment == id),
            None => fcps.last_mut(),
        };
        match target {
            Some(fcp) => fcp.transitions.push(Transition { at, kind }),
            None => self.warn(Some(notice), WarningKind::OrphanNotice),
        }
    }
}

fn action_of(c: &CommentSnapshot) -> Action {
    Action {
        by: c.author.clone(),
        at: c.created_at,
        comment: c.id,
    }
}

/// Matches a team argument the way rfcbot does:
/// by label with or without `T-`, or by GitHub team ping.
fn match_team<'t>(teams: &'t [Team], arg: &str) -> Option<&'t Team> {
    let bare = arg.strip_prefix("T-").unwrap_or(arg);
    let ping = arg.strip_prefix('@').unwrap_or(arg);
    teams.iter().find(|t| {
        let label = t.label.as_str();
        label.strip_prefix("T-").unwrap_or(label) == bare || (!t.ping.is_empty() && t.ping == ping)
    })
}

/// Adds the reversions rfcbot performs without comment.
///
/// A concern raised during the comment period sends the FCP back to review,
/// and rfcbot only edits labels and the status comment when that happens.
fn infer_reversions(fcp: &mut Fcp) {
    let mut raises: Vec<(jiff::Timestamp, String)> = fcp
        .concerns
        .iter()
        .filter_map(|c| Some((c.raised.as_ref()?.at, c.name.clone())))
        .collect();
    raises.sort();

    fcp.transitions.sort_by_key(|t| t.at);
    for (at, concern) in raises {
        let in_period = fcp
            .transitions
            .iter()
            .take_while(|t| t.at <= at)
            .last()
            .is_some_and(|t| t.kind == TransitionKind::Started);
        if in_period {
            let pos = fcp.transitions.partition_point(|t| t.at <= at);
            fcp.transitions.insert(
                pos,
                Transition {
                    at,
                    kind: TransitionKind::Reverted { concern },
                },
            );
        }
    }
}
