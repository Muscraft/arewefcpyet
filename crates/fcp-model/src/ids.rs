use std::borrow::Borrow;
use std::fmt;

use serde::{Deserialize, Serialize};

macro_rules! string_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            pub fn new(s: impl Into<String>) -> Self {
                Self(s.into())
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl From<&str> for $name {
            fn from(s: &str) -> Self {
                Self::new(s)
            }
        }
    };
}

string_id! {
    /// A GitHub login.
    ///
    /// Compared ignoring ASCII case, as GitHub does:
    /// the team API may spell a login differently from rfcbot's comments.
    /// Displays as spelled.
    Login
}

impl Login {
    /// Whether this is the login `other`, in any case.
    pub fn matches(&self, other: &str) -> bool {
        self.0.eq_ignore_ascii_case(other)
    }

    fn folded(&self) -> impl Iterator<Item = u8> + '_ {
        self.0.bytes().map(|b| b.to_ascii_lowercase())
    }
}

impl PartialEq for Login {
    fn eq(&self, other: &Self) -> bool {
        self.matches(&other.0)
    }
}

impl Eq for Login {}

impl std::hash::Hash for Login {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        for b in self.folded() {
            state.write_u8(b);
        }
        state.write_u8(0xff);
    }
}

impl PartialOrd for Login {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Login {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.folded().cmp(other.folded())
    }
}

string_id! {
    /// An rfcbot team label, such as `T-cargo`.
    #[derive(PartialEq, Eq, Hash, PartialOrd, Ord)]
    TeamLabel
}

impl Borrow<str> for TeamLabel {
    fn borrow(&self) -> &str {
        &self.0
    }
}

string_id! {
    /// A GitHub repository in `owner/name` form.
    #[derive(PartialEq, Eq, Hash, PartialOrd, Ord)]
    Repo
}

impl Borrow<str> for Repo {
    fn borrow(&self) -> &str {
        &self.0
    }
}

/// A GitHub issue comment id.
///
/// GitHub allocates these globally and in increasing order,
/// so comparing two ids orders their comments by creation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CommentId(pub u64);

impl fmt::Display for CommentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// An issue or pull request, which share one number space per repository.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct IssueRef {
    pub repo: Repo,
    pub number: u64,
}

impl IssueRef {
    /// GitHub redirects `/issues/N` to `/pull/N` for pull requests.
    pub fn url(&self) -> String {
        format!("https://github.com/{}/issues/{}", self.repo, self.number)
    }

    pub fn comment_url(&self, comment: CommentId) -> String {
        format!("{}#issuecomment-{comment}", self.url())
    }
}

impl fmt::Display for IssueRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}#{}", self.repo, self.number)
    }
}
