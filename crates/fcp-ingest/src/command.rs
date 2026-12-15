//! Parsing of `@rfcbot` commands in people's comments.
//!
//! Mirrors the grammar in rfcbot-rs `src/github/command.rs`,
//! including its quirks: any line that starts with a mention is a command,
//! even inside a code block, while quoted lines (`> @rfcbot ...`) are not.

use fcp_model::Disposition;

pub(crate) const MENTIONS: &[&str] = &["@rfcbot", "@rust-rfcbot"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// `teams` holds the raw comma-separated arguments,
    /// such as `T-lang` or `@rust-lang/libs`.
    Propose {
        disposition: Disposition,
        teams: Vec<String>,
    },
    Cancel,
    Reviewed,
    Concern(String),
    Resolve(String),
}

/// All recognized commands in `body`, in order.
pub fn parse_all(body: &str) -> Vec<Command> {
    body.lines().filter_map(parse_line).collect()
}

fn parse_line(line: &str) -> Option<Command> {
    let line = line.trim();
    let rest = MENTIONS.iter().find_map(|m| line.strip_prefix(m))?;
    let rest = rest
        .trim_start()
        .strip_prefix(':')
        .unwrap_or(rest)
        .trim_start();

    let (first, after) = split_word(rest);
    let (subcommand, args) = match first {
        "fcp" | "pr" => split_word(after),
        _ => (first, after),
    };
    let args = args.trim();

    let propose = |disposition| Command::Propose {
        disposition,
        teams: args
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect(),
    };
    Some(match subcommand {
        "merge" | "merged" | "merging" | "merges" => propose(Disposition::Merge),
        "close" | "closed" | "closing" | "closes" => propose(Disposition::Close),
        "postpone" | "postponed" | "postponing" | "postpones" => propose(Disposition::Postpone),
        "cancel" | "canceled" | "canceling" | "cancels" => Command::Cancel,
        "reviewed" | "review" | "reviewing" | "reviews" => Command::Reviewed,
        "concern" | "concerned" | "concerning" | "concerns" => Command::Concern(args.to_owned()),
        "resolve" | "resolved" | "resolving" | "resolves" => Command::Resolve(args.to_owned()),
        _ => return None,
    })
}

fn split_word(s: &str) -> (&str, &str) {
    let s = s.trim_start();
    s.split_once(char::is_whitespace).unwrap_or((s, ""))
}
