use std::collections::BTreeSet;
use std::path::PathBuf;

use anyhow::{Context as _, bail};
use clap::{Parser, Subcommand};
use fcp_collect::convert::{self, People, RfcbotTeams};
use fcp_collect::github::{GitHub, RateLimited, SEARCH_CAP};
use fcp_collect::store::Store;
use fcp_ingest::assemble::assemble;
use fcp_model::{Person, Repo, Team};
use jiff::{SignedDuration, Timestamp};

const TEAM_API: &str = "https://team-api.infra.rust-lang.org/v1";
/// Organizations rfcbot operates in.
const ORGS: &str = "org:rust-lang org:rust-lang-nursery org:rust-lang-deprecated";
/// rfcbot launched in 2016; nothing older can hold an FCP.
const HISTORY_START: &str = "2016-01-01T00:00:00Z";

/// Collects FCP evidence from GitHub into a data directory.
#[derive(Parser)]
#[command(version)]
struct Cli {
    /// The data directory, normally a checkout of the `data` branch.
    #[arg(long, default_value = "data", global = true)]
    data: PathBuf,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Refresh teams.json and people.json from the rust-lang team API.
    Teams,
    /// Snapshot issues from GitHub.
    ///
    /// By default, refreshes every issue with a live FCP
    /// and every FCP-related issue updated within `--updated-within`.
    /// Reads a token from `GITHUB_TOKEN`.
    Fetch {
        /// How far back to look for updated issues, such as `2h` or `72h`.
        #[arg(long, default_value = "2h")]
        updated_within: SignedDuration,
        /// Also snapshot every issue rfcbot ever commented on
        /// that is not stored yet. Resumable.
        #[arg(long)]
        backfill: bool,
        /// Fetch only these issues, as `owner/repo#number`.
        #[arg(long = "issue", value_parser = parse_issue)]
        issues: Vec<(Repo, u64)>,
    },
    /// Rebuild dataset.json and warnings.txt from stored files.
    Build,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let store = Store::new(&cli.data);
    let token = std::env::var("GITHUB_TOKEN").ok().filter(|t| !t.is_empty());
    if token.is_none() {
        eprintln!("warning: GITHUB_TOKEN is unset; GitHub allows 60 requests an hour without it");
    }
    let github = GitHub::new(token);
    match cli.command {
        Command::Teams => teams(&store, &github),
        Command::Fetch {
            updated_within,
            backfill,
            issues,
        } => fetch(&store, &github, updated_within, backfill, issues),
        Command::Build => build(&store),
    }
}

fn parse_issue(s: &str) -> Result<(Repo, u64), String> {
    let (repo, number) = s
        .split_once('#')
        .ok_or_else(|| format!("expected owner/repo#number, got `{s}`"))?;
    let number = number
        .parse()
        .map_err(|e| format!("bad number in `{s}`: {e}"))?;
    if repo.split('/').count() != 2 {
        return Err(format!("expected owner/repo#number, got `{s}`"));
    }
    Ok((Repo::new(repo), number))
}

fn teams(store: &Store, github: &GitHub) -> anyhow::Result<()> {
    let rfcbot: RfcbotTeams = github.public_json(&format!("{TEAM_API}/rfcbot.json"))?;
    let people: People = github.public_json(&format!("{TEAM_API}/people.json"))?;
    let teams = convert::teams(&rfcbot);
    let people = convert::people(&people);
    let changed = store.write("teams.json", &teams)? | store.write("people.json", &people)?;
    eprintln!(
        "{} teams, {} people{}",
        teams.len(),
        people.len(),
        if changed { "" } else { ", unchanged" }
    );
    Ok(())
}

fn fetch(
    store: &Store,
    github: &GitHub,
    updated_within: SignedDuration,
    backfill: bool,
    issues: Vec<(Repo, u64)>,
) -> anyhow::Result<()> {
    let mut targets: BTreeSet<(Repo, u64)> = issues.into_iter().collect();
    if targets.is_empty() {
        targets.extend(live_issues(store)?);
        let live = targets.len();

        let since = (Timestamp::now() - updated_within).strftime("%Y-%m-%dT%H:%M:%S+00:00");
        for query in [
            format!("{ORGS} commenter:rust-rfcbot updated:>={since}"),
            // Compiler MCPs share the labels but are run by triagebot, not rfcbot.
            format!(
                "{ORGS} label:proposed-final-comment-period,final-comment-period,finished-final-comment-period -label:major-change updated:>={since}"
            ),
        ] {
            let result = github.search(&query)?;
            if result.total > SEARCH_CAP {
                bail!(
                    "`{query}` matches {} issues; narrow --updated-within",
                    result.total
                );
            }
            targets.extend(result.issues);
        }
        eprintln!(
            "{live} with live FCPs, {} after recent updates",
            targets.len()
        );

        if backfill {
            let mut history = BTreeSet::new();
            let start: Timestamp = HISTORY_START.parse()?;
            for bot in ["rfcbot", "rust-rfcbot"] {
                search_sliced(
                    github,
                    &format!("{ORGS} commenter:{bot}"),
                    start,
                    Timestamp::now(),
                    &mut history,
                )?;
            }
            let missing: Vec<_> = history
                .into_iter()
                .filter(|(repo, n)| !store.has_snapshot(repo, *n))
                .collect();
            eprintln!("backfill: {} not stored yet", missing.len());
            targets.extend(missing);
        }
    }

    let total = targets.len();
    let (mut changed, mut gone) = (0, 0);
    let mut failed = Vec::new();
    for (i, (repo, number)) in targets.iter().enumerate() {
        if i > 0 && i % 50 == 0 {
            eprintln!("{i}/{total}");
        }
        match snapshot(github, repo, *number) {
            Ok(Some(snapshot)) => {
                if (&snapshot.repo, snapshot.number) != (repo, *number) {
                    // Transferred: file it under its new home only.
                    store.remove_snapshot(repo, *number)?;
                }
                changed += usize::from(store.write_snapshot(&snapshot)?);
            }
            Ok(None) => {
                gone += 1;
                eprintln!("warning: {repo}#{number} is gone; keeping its last snapshot");
            }
            Err(e) if e.is::<RateLimited>() => {
                // Progress so far is stored, and a rerun picks up the rest.
                eprintln!("stopping at {i}/{total}: {e}");
                break;
            }
            Err(e) => {
                eprintln!("warning: {repo}#{number}: {e:#}");
                failed.push(format!("{repo}#{number}"));
            }
        }
    }
    eprintln!(
        "fetched {total}: {changed} changed, {gone} gone, {} failed",
        failed.len()
    );
    if !failed.is_empty() {
        eprintln!("failed: {}", failed.join(" "));
    }
    if !failed.is_empty() && failed.len() == total {
        bail!("every fetch failed");
    }
    Ok(())
}

/// Issues whose stored snapshot has an FCP that can still change.
fn live_issues(store: &Store) -> anyhow::Result<Vec<(Repo, u64)>> {
    let teams: Vec<Team> = store.read("teams.json").unwrap_or_default();
    Ok(store
        .snapshots()?
        .iter()
        .filter(|s| {
            assemble(s, &teams)
                .fcps
                .iter()
                .any(|f| f.status().is_live())
        })
        .map(|s| (s.repo.clone(), s.number))
        .collect())
}

/// Runs `query` over `created` ranges small enough to stay under the search cap.
fn search_sliced(
    github: &GitHub,
    query: &str,
    from: Timestamp,
    until: Timestamp,
    out: &mut BTreeSet<(Repo, u64)>,
) -> anyhow::Result<()> {
    let fmt = |t: Timestamp| t.strftime("%Y-%m-%dT%H:%M:%S+00:00").to_string();
    let ranged = format!("{query} created:{}..{}", fmt(from), fmt(until));
    let result = github.search(&ranged)?;
    if result.total <= SEARCH_CAP {
        eprintln!("{ranged}: {}", result.total);
        out.extend(result.issues);
        return Ok(());
    }
    let span = until.duration_since(from);
    if span < SignedDuration::from_hours(1) {
        bail!("`{ranged}` still exceeds the search cap");
    }
    let mid = from + span / 2;
    search_sliced(github, query, from, mid, out)?;
    search_sliced(github, query, mid, until, out)
}

fn snapshot(
    github: &GitHub,
    repo: &Repo,
    number: u64,
) -> anyhow::Result<Option<fcp_ingest::snapshot::IssueSnapshot>> {
    let Some(issue) = github.issue(repo, number)? else {
        return Ok(None);
    };
    // Comments live under the issue's current home, which differs after a transfer.
    let comments = github.comments(&issue.repo(), issue.number)?;
    Ok(Some(convert::snapshot(&issue, &comments)))
}

fn build(store: &Store) -> anyhow::Result<()> {
    let teams: Vec<Team> = store
        .read("teams.json")
        .context("run `fcp-collect teams` first")?;
    let people: Vec<Person> = store.read("people.json")?;
    let snapshots = store.snapshots()?;
    let (dataset, warnings) = fcp_ingest::build(&snapshots, teams, people);

    let mut lines: Vec<String> = warnings.iter().map(ToString::to_string).collect();
    lines.sort();
    let mut text = lines.join("\n");
    if !text.is_empty() {
        text.push('\n');
    }
    let changed =
        store.write("dataset.json", &dataset)? | store.write_text("warnings.txt", &text)?;
    eprintln!(
        "{} snapshots: {} issues, {} FCPs, {} warnings{}",
        snapshots.len(),
        dataset.issues.len(),
        dataset.fcps.len(),
        warnings.len(),
        if changed { "" } else { ", unchanged" }
    );
    Ok(())
}
