use std::path::PathBuf;

use fcp_collect::store::Store;
use fcp_ingest::snapshot::IssueSnapshot;
use fcp_model::{IssueKind, IssueState, Repo};

fn dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn snapshot(repo: &str, number: u64, title: &str) -> IssueSnapshot {
    IssueSnapshot {
        repo: repo.into(),
        number,
        title: title.into(),
        kind: IssueKind::Issue,
        state: IssueState::Open,
        author: "alice".into(),
        created_at: "2026-01-01T00:00:00Z".parse().unwrap(),
        closed_at: None,
        labels: vec![],
        comments: vec![],
    }
}

#[test]
fn writes_only_on_change() {
    let root = dir("writes_only_on_change");
    let store = Store::new(&root);
    let a = snapshot("rust-lang/cargo", 1, "first");

    assert!(store.write_snapshot(&a).unwrap(), "new file");
    assert!(!store.write_snapshot(&a).unwrap(), "same bytes");
    assert!(
        store
            .write_snapshot(&snapshot("rust-lang/cargo", 1, "renamed"))
            .unwrap()
    );

    assert!(root.join("snapshots/rust-lang/cargo/1.json").is_file());
    let leftovers: Vec<_> = std::fs::read_dir(root.join("snapshots/rust-lang/cargo"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .filter(|n| n.to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
}

#[test]
fn lists_and_removes_snapshots() {
    let store = Store::new(dir("lists_and_removes_snapshots"));
    for (repo, n) in [
        ("rust-lang/rust", 2),
        ("rust-lang/cargo", 7),
        ("rust-lang/rust", 10),
    ] {
        store.write_snapshot(&snapshot(repo, n, "t")).unwrap();
    }
    let keys = |store: &Store| -> Vec<String> {
        store
            .snapshots()
            .unwrap()
            .iter()
            .map(|s| format!("{}#{}", s.repo, s.number))
            .collect()
    };
    assert_eq!(
        keys(&store),
        ["rust-lang/cargo#7", "rust-lang/rust#10", "rust-lang/rust#2"]
    );

    let rust = Repo::new("rust-lang/rust");
    store.remove_snapshot(&rust, 2).unwrap();
    store.remove_snapshot(&rust, 2).unwrap();
    assert!(!store.has_snapshot(&rust, 2));
    assert_eq!(keys(&store), ["rust-lang/cargo#7", "rust-lang/rust#10"]);
}
