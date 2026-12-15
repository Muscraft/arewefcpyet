use std::path::Path;

use fcp_ingest::assemble::assemble;
use fcp_ingest::snapshot::IssueSnapshot;
use fcp_model::Team;
use snapbox::{Data, IntoJson as _, assert_data_eq};

/// Every fixture's reconstructed FCPs, with the derived status alongside.
#[test]
fn assemble_fixtures() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let teams: Vec<Team> =
        serde_json::from_slice(&std::fs::read(tests.join("teams.json")).unwrap()).unwrap();
    let mut fixtures: Vec<_> = std::fs::read_dir(tests.join("fixtures"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    fixtures.sort();

    for path in fixtures {
        let snapshot: IssueSnapshot =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let assembled = assemble(&snapshot, &teams);
        let actual = serde_json::json!({
            "fcps": assembled.fcps.iter().map(|fcp| serde_json::json!({
                "status": format!("{:?}", fcp.status()),
                "fcp": fcp,
            })).collect::<Vec<_>>(),
            "warnings": assembled.warnings.iter().map(ToString::to_string).collect::<Vec<_>>(),
        });
        let name = path.file_stem().unwrap().to_str().unwrap();
        let expected = tests
            .join("snapshots/assemble")
            .join(format!("{name}.json"));
        assert_data_eq!(actual.into_json(), Data::read_from(&expected, None));
    }
}
