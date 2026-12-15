use serde::{Deserialize, Serialize};

use crate::{Login, TeamLabel};

/// A team as rfcbot sees it: a label it accepts and the people it asks to review.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Team {
    pub label: TeamLabel,
    pub name: String,
    /// The GitHub team rfcbot accepts in place of the label, such as `rust-lang/cargo`.
    pub ping: String,
    /// The current roster.
    /// An FCP freezes its reviewers when proposed,
    /// so the two can differ.
    pub members: Vec<Login>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    pub login: Login,
    pub name: Option<String>,
}
