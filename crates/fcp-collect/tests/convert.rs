use std::path::{Path, PathBuf};

use fcp_collect::convert::{self, GhComment, GhIssue, People, RfcbotTeams};
use serde::de::DeserializeOwned;
use snapbox::{IntoJson as _, assert_data_eq, file, str};

fn fixture<T: DeserializeOwned>(name: &str) -> T {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

#[test]
fn snapshot_keeps_only_rfcbot_comments() {
    let issue: GhIssue = fixture("cargo-17858.issue.json");
    let comments: Vec<GhComment> = fixture("cargo-17858.comments.json");
    assert_eq!(comments.len(), 9);
    let snapshot = convert::snapshot(&issue, &comments);
    assert_data_eq!(snapshot.into_json(), file!["snapshots/cargo-17858.json"]);
}

#[test]
fn transferred_issue_is_filed_under_its_new_repository() {
    // Requested as rust-lang/style-team#211; GitHub redirected to the new home.
    let issue: GhIssue = fixture("style-team-211.issue.json");
    let snapshot = convert::snapshot(&issue, &[]);
    assert_data_eq!(
        format!("{}#{}", snapshot.repo, snapshot.number),
        str!["rust-lang/rust#152763"]
    );
}

#[test]
fn team_api() {
    let teams = convert::teams(&fixture::<RfcbotTeams>("rfcbot.json"));
    let people = convert::people(&fixture::<People>("people.json"));
    assert_data_eq!(
        serde_json::json!({ "teams": teams, "people": people }).into_json(),
        str![[r#"
{
  "people": [
    {
      "login": "nameless",
      "name": null
    },
    {
      "login": "weihanglo",
      "name": "Weihang Lo"
    }
  ],
  "teams": [
    {
      "label": "T-cargo",
      "members": [
        "0xPoe",
        "arlosi",
        "Eh2406",
        "epage",
        "joshtriplett",
        "Muscraft",
        "ranger-ross",
        "weihanglo"
      ],
      "name": "Cargo",
      "ping": "rust-lang/cargo"
    },
    {
      "label": "T-lang",
      "members": [
        "joshtriplett",
        "nikomatsakis",
        "scottmcm",
        "tmandry",
        "traviscross"
      ],
      "name": "Language",
      "ping": "rust-lang/lang"
    }
  ]
}
"#]]
    );
}
