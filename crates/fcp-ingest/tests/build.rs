use std::path::Path;

use fcp_ingest::snapshot::IssueSnapshot;
use fcp_model::Team;
use snapbox::{IntoJson as _, assert_data_eq, file};

/// Which teams each FCP lands on when all fixtures are built together,
/// since a team can be known from one issue and named on another.
#[test]
fn teams_across_issues() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let teams: Vec<Team> =
        serde_json::from_slice(&std::fs::read(tests.join("teams.json")).unwrap()).unwrap();
    let mut paths: Vec<_> = std::fs::read_dir(tests.join("fixtures"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    paths.sort();
    let snapshots: Vec<IssueSnapshot> = paths
        .iter()
        .map(|p| serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap())
        .collect();

    let (dataset, _) = fcp_ingest::build(&snapshots, teams, Vec::new());
    let actual = serde_json::json!({
        "fcps": dataset.fcps.iter().map(|f| serde_json::json!({
            "issue": format!("{}#{}", f.issue.repo, f.issue.number),
            "teams": f.teams,
            "teams_source": f.teams_source,
        })).collect::<Vec<_>>(),
        "teams": dataset.teams.iter().map(|t| t.label.as_str()).collect::<Vec<_>>(),
    });
    assert_data_eq!(actual.into_json(), file!["snapshots/build.json"]);
}
