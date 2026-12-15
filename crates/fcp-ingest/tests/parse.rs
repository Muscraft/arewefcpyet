use std::fmt::Write as _;
use std::path::Path;

use fcp_ingest::{bot, command};
use snapbox::{Data, assert_data_eq, str};

/// Every comment in every fixture, as each parser sees it.
#[test]
fn parse_fixture_comments() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut fixtures: Vec<_> = std::fs::read_dir(tests.join("fixtures"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    fixtures.sort();

    for path in fixtures {
        let snapshot: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let mut out = String::new();
        for c in snapshot["comments"].as_array().unwrap() {
            let id = &c["id"];
            let author = c["author"].as_str().unwrap();
            let body = c["body"].as_str().unwrap();
            if bot::is_bot(author) {
                writeln!(out, "{id} {author}: {:#?}", bot::parse(body)).unwrap();
            } else {
                let commands = command::parse_all(body);
                if !commands.is_empty() {
                    writeln!(out, "{id} {author}: {commands:?}").unwrap();
                }
            }
        }
        let name = path.file_stem().unwrap().to_str().unwrap();
        let expected = tests.join("snapshots/parse").join(format!("{name}.txt"));
        assert_data_eq!(out, Data::read_from(&expected, None).raw());
    }
}

#[test]
fn command_grammar() {
    let lines = [
        "@rfcbot fcp merge",
        "@rfcbot merge lang",
        "@rfcbot fcp merge T-lang, @rust-lang/libs",
        "@rfcbot: fcp cancel",
        "   @rfcbot : resolved anchor formatting",
        "@rust-rfcbot concern deref How about `Deref`?",
        "@rfcbot pr close",
        "@rfcbot reviewed",
        "@rfcbot approve",
        "> @rfcbot concern quoted",
        "see @rfcbot concern mid-line",
        "@rfcbot fcp",
    ];
    let mut out = String::new();
    for line in lines {
        writeln!(out, "{line:?} => {:?}", command::parse_all(line)).unwrap();
    }
    assert_data_eq!(
        out,
        str![[r#"
"@rfcbot fcp merge" => [Propose { disposition: Merge, teams: [] }]
"@rfcbot merge lang" => [Propose { disposition: Merge, teams: ["lang"] }]
"@rfcbot fcp merge T-lang, @rust-lang/libs" => [Propose { disposition: Merge, teams: ["T-lang", "@rust-lang/libs"] }]
"@rfcbot: fcp cancel" => [Cancel]
"   @rfcbot : resolved anchor formatting" => [Resolve("anchor formatting")]
"@rust-rfcbot concern deref How about `Deref`?" => [Concern("deref How about `Deref`?")]
"@rfcbot pr close" => [Propose { disposition: Close, teams: [] }]
"@rfcbot reviewed" => [Reviewed]
"@rfcbot approve" => []
"> @rfcbot concern quoted" => []
"see @rfcbot concern mid-line" => []
"@rfcbot fcp" => []

"#]]
    );
}
