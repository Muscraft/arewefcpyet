//! The data directory, which the hourly job commits to the `data` branch.
//!
//! ```text
//! snapshots/<owner>/<repo>/<number>.json   one IssueSnapshot per issue
//! teams.json, people.json                  from the team API
//! dataset.json                             built from all of the above
//! warnings.txt                             what ingest could not make sense of
//! ```
//!
//! Files are written only when their content changes,
//! and always in the same byte-for-byte form,
//! so an unchanged run leaves nothing to commit.

use std::path::{Path, PathBuf};

use anyhow::Context as _;
use fcp_ingest::snapshot::IssueSnapshot;
use fcp_model::Repo;
use serde::Serialize;
use serde::de::DeserializeOwned;

pub struct Store {
    root: PathBuf,
}

impl Store {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn snapshot_path(&self, repo: &Repo, number: u64) -> PathBuf {
        self.root
            .join("snapshots")
            .join(repo.as_str())
            .join(format!("{number}.json"))
    }

    pub fn has_snapshot(&self, repo: &Repo, number: u64) -> bool {
        self.snapshot_path(repo, number).exists()
    }

    /// Returns whether the stored file changed.
    pub fn write_snapshot(&self, snapshot: &IssueSnapshot) -> anyhow::Result<bool> {
        write_json(
            &self.snapshot_path(&snapshot.repo, snapshot.number),
            snapshot,
        )
    }

    pub fn remove_snapshot(&self, repo: &Repo, number: u64) -> anyhow::Result<()> {
        let path = self.snapshot_path(repo, number);
        match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(e).with_context(|| format!("removing {}", path.display()))
            }
            _ => Ok(()),
        }
    }

    /// All stored snapshots, in path order.
    pub fn snapshots(&self) -> anyhow::Result<Vec<IssueSnapshot>> {
        let mut paths = Vec::new();
        let dir = self.root.join("snapshots");
        if dir.exists() {
            collect_json(&dir, &mut paths)?;
        }
        paths.sort();
        paths.iter().map(|p| read_json(p)).collect()
    }

    pub fn read<T: DeserializeOwned>(&self, name: &str) -> anyhow::Result<T> {
        read_json(&self.root.join(name))
    }

    /// Returns whether the stored file changed.
    pub fn write<T: Serialize>(&self, name: &str, value: &T) -> anyhow::Result<bool> {
        write_json(&self.root.join(name), value)
    }

    /// Returns whether the stored file changed.
    pub fn write_text(&self, name: &str, text: &str) -> anyhow::Result<bool> {
        write_if_changed(&self.root.join(name), text.as_bytes())
    }
}

fn collect_json(dir: &Path, out: &mut Vec<PathBuf>) -> anyhow::Result<()> {
    for entry in std::fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let path = entry?.path();
        if path.is_dir() {
            collect_json(&path, out)?;
        } else if path.extension().is_some_and(|e| e == "json") {
            out.push(path);
        }
    }
    Ok(())
}

fn read_json<T: DeserializeOwned>(path: &Path) -> anyhow::Result<T> {
    let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    serde_json::from_slice(&bytes).with_context(|| format!("decoding {}", path.display()))
}

fn write_json<T: Serialize>(path: &Path, value: &T) -> anyhow::Result<bool> {
    let mut bytes = serde_json::to_vec_pretty(value)?;
    bytes.push(b'\n');
    write_if_changed(path, &bytes)
}

/// Writes through a temporary file and a rename,
/// so an interrupted run never leaves a truncated file behind.
fn write_if_changed(path: &Path, bytes: &[u8]) -> anyhow::Result<bool> {
    if std::fs::read(path).is_ok_and(|old| old == bytes) {
        return Ok(false);
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("creating {}", parent.display()))?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes).with_context(|| format!("writing {}", tmp.display()))?;
    std::fs::rename(&tmp, path).with_context(|| format!("renaming to {}", path.display()))?;
    Ok(true)
}
