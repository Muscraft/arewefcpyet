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
    /// Known only from issue labels because the team API does not list it,
    /// so `ping` and `members` are empty rather than known.
    #[serde(default, skip_serializing_if = "is_false")]
    pub unlisted: bool,
}

fn is_false(b: &bool) -> bool {
    !b
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    pub login: Login,
    pub name: Option<String>,
}
