//! Domain model of Rust project final comment periods (FCPs).
//!
//! The types record what happened to each FCP,
//! as reconstructed from rfcbot's comments on GitHub.
//! They know nothing about GitHub's API shapes or about any page layout,
//! so the collector and the site can each be replaced
//! without touching the other.
//!
//! Only facts are stored.
//! Anything that can be computed from facts
//! (current status, what an FCP is waiting on, a person's queue)
//! lives in [`analysis`] and is never serialized.

pub mod analysis;
mod fcp;
mod ids;
mod team;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

pub use fcp::{
    Action, Concern, ConcernState, Disposition, Fcp, Issue, IssueKind, IssueState, Review,
    TeamsSource, Transition, TransitionKind,
};
pub use ids::{CommentId, IssueRef, Login, Repo, TeamLabel};
pub use team::{Person, Team};

/// Version of the serialized [`Dataset`] layout.
///
/// Bump it on any change that an older reader would misinterpret.
pub const SCHEMA_VERSION: u32 = 1;

/// Everything the site renders from, as one serializable value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dataset {
    pub schema_version: u32,
    /// The newest moment any fact in the dataset describes.
    ///
    /// Derived from the data rather than the clock,
    /// so rebuilding from unchanged inputs yields an identical dataset.
    pub as_of: Timestamp,
    /// Issues and pull requests that have had at least one FCP.
    pub issues: Vec<Issue>,
    pub fcps: Vec<Fcp>,
    /// Teams that rfcbot can tag, with their current rosters.
    pub teams: Vec<Team>,
    pub people: Vec<Person>,
}
