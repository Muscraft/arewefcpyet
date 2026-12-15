//! Parsing of comments that rfcbot writes.
//!
//! The formats follow `RfcBotComment::format` in rust-lang/rfcbot-rs.
//! Older comments differ only in wording that the parser skips over,
//! such as the "Team member" prefix on proposals.

use fcp_model::{CommentId, Disposition, Login, Review};

/// Accounts rfcbot has posted from.
pub const BOT_LOGINS: &[&str] = &["rfcbot", "rust-rfcbot"];

pub fn is_bot(login: &str) -> bool {
    BOT_LOGINS.contains(&login)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BotComment {
    /// The status comment, which rfcbot keeps editing while sign-offs are collected.
    Proposal(Proposal),
    Started {
        status_comment: Option<CommentId>,
    },
    Finished {
        status_comment: Option<CommentId>,
        disposition: Option<Disposition>,
    },
    Cancelled {
        by: Login,
    },
    /// Polls, error replies, and anything unrecognized.
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposal {
    pub initiator: Login,
    pub disposition: Disposition,
    pub reviews: Vec<Review>,
    pub concerns: Vec<ListedConcern>,
}

/// A concern as the status comment lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedConcern {
    pub name: String,
    pub state: ListedConcernState,
}

/// rfcbot links the raising comment of an active concern
/// but only the resolving comment of a resolved one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListedConcernState {
    Active { raised: Option<CommentId> },
    Resolved { resolution: Option<CommentId> },
}

pub fn parse(body: &str) -> BotComment {
    if let Some(proposal) = parse_proposal(body) {
        return BotComment::Proposal(proposal);
    }
    if body.contains("This is now entering its final comment period") {
        return BotComment::Started {
            status_comment: comment_id_in(body),
        };
    }
    // Before 2017, rfcbot said only "The final comment period is now complete."
    if body.contains("The final comment period")
        && (body.contains("is now **complete**") || body.contains("is now complete"))
    {
        let disposition = body
            .split_once("with a disposition to **")
            .and_then(|(_, rest)| rest.split_once("**"))
            .and_then(|(word, _)| parse_disposition(word));
        return BotComment::Finished {
            status_comment: comment_id_in(body),
            disposition,
        };
    }
    if let Some(login) = body
        .trim()
        .strip_suffix(" proposal cancelled.")
        .and_then(|s| s.strip_prefix('@'))
    {
        return BotComment::Cancelled { by: login.into() };
    }
    BotComment::Other
}

fn parse_proposal(body: &str) -> Option<Proposal> {
    let (head, rest) = body.split_once(" has proposed to ")?;
    // `head` is "@login" or, in older comments, "Team member @login".
    let initiator = head.rsplit_once('@').map_or(head, |(_, login)| login);
    if initiator.is_empty() || initiator.contains(char::is_whitespace) {
        return None;
    }
    let disposition = parse_disposition(rest.split_whitespace().next()?)?;

    let mut reviews = Vec::new();
    let mut concerns = Vec::new();
    let mut in_concerns = false;
    for line in body.lines() {
        if let Some(review) = parse_review(line) {
            reviews.push(review);
        } else if line == "Concerns:" {
            in_concerns = true;
        } else if in_concerns {
            match line.strip_prefix("* ") {
                Some(item) => concerns.push(parse_concern(item)),
                None if line.is_empty() => {}
                None => in_concerns = false,
            }
        }
    }

    Some(Proposal {
        initiator: initiator.into(),
        disposition,
        reviews,
        concerns,
    })
}

fn parse_review(line: &str) -> Option<Review> {
    let (approved, rest) = if let Some(rest) = line.strip_prefix("* [x] @") {
        (true, rest)
    } else {
        (false, line.strip_prefix("* [ ] @")?)
    };
    let login = rest.split_whitespace().next()?;
    Some(Review {
        reviewer: login.into(),
        approved,
    })
}

fn parse_concern(item: &str) -> ListedConcern {
    // "~~name~~ resolved by <url>"
    if let Some((name, tail)) = item.strip_prefix("~~").and_then(|s| s.split_once("~~")) {
        return ListedConcern {
            name: name.to_owned(),
            state: ListedConcernState::Resolved {
                resolution: comment_id_in(tail),
            },
        };
    }
    // "name (<url>)", where the name itself may contain spaces or parentheses.
    if let Some((name, tail)) = item.strip_suffix(')').and_then(|s| s.rsplit_once(" ("))
        && let Some(id) = comment_id_in(tail)
    {
        return ListedConcern {
            name: name.to_owned(),
            state: ListedConcernState::Active { raised: Some(id) },
        };
    }
    ListedConcern {
        name: item.to_owned(),
        state: ListedConcernState::Active { raised: None },
    }
}

fn parse_disposition(word: &str) -> Option<Disposition> {
    match word {
        "merge" => Some(Disposition::Merge),
        "close" => Some(Disposition::Close),
        "postpone" => Some(Disposition::Postpone),
        _ => None,
    }
}

/// The first `#issuecomment-<id>` anchor in `text`.
fn comment_id_in(text: &str) -> Option<CommentId> {
    let (_, rest) = text.split_once("#issuecomment-")?;
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    rest[..end].parse().ok().map(CommentId)
}
