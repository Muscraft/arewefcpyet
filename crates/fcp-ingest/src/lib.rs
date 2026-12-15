//! Reconstructs FCPs from rfcbot's comments on GitHub.
//!
//! rfcbot's own comments are the authority:
//! they reflect its permission checks and deduplication,
//! which replaying `@rfcbot` commands could not reproduce.
//! People's command comments are read only to fill in
//! what rfcbot leaves out, such as who raised a concern and when.

pub mod assemble;
pub mod bot;
pub mod command;
pub mod snapshot;

use fcp_model::{Dataset, Person, SCHEMA_VERSION, Team};
use jiff::Timestamp;

use crate::assemble::Warning;
use crate::snapshot::IssueSnapshot;

/// Builds the dataset from every stored issue snapshot.
///
/// Issues without any FCP are left out.
/// The output depends on the inputs alone,
/// so the stored dataset only changes when the facts do.
pub fn build(
    snapshots: &[IssueSnapshot],
    teams: Vec<Team>,
    people: Vec<Person>,
) -> (Dataset, Vec<Warning>) {
    let mut issues = Vec::new();
    let mut fcps = Vec::new();
    let mut warnings = Vec::new();
    for snapshot in snapshots {
        let assembled = assemble::assemble(snapshot, &teams);
        warnings.extend(assembled.warnings);
        if !assembled.fcps.is_empty() {
            issues.push(assembled.issue);
            fcps.extend(assembled.fcps);
        }
    }
    issues.sort_by(|a, b| a.id.cmp(&b.id));
    fcps.sort_by_key(|f| f.status_comment);

    let dataset = Dataset {
        schema_version: SCHEMA_VERSION,
        as_of: as_of(snapshots),
        issues,
        fcps,
        teams,
        people,
    };
    (dataset, warnings)
}

fn as_of(snapshots: &[IssueSnapshot]) -> Timestamp {
    snapshots
        .iter()
        .flat_map(|s| {
            let comments = s.comments.iter().map(|c| c.updated_at);
            [Some(s.created_at), s.closed_at]
                .into_iter()
                .flatten()
                .chain(comments)
        })
        .max()
        .unwrap_or(Timestamp::UNIX_EPOCH)
}
