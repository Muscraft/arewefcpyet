use std::path::PathBuf;

use anyhow::Context as _;
use clap::Parser;
use fcp_model::{Person, Team};
use fcp_store::Store;
use jiff::Timestamp;

/// Builds the dataset from a data directory and renders the static site.
#[derive(Parser)]
#[command(version)]
struct Cli {
    /// The data directory, normally a checkout of the `data` branch.
    #[arg(long, default_value = "data")]
    data: PathBuf,
    /// Where to write the site. Existing files are overwritten, not removed.
    #[arg(long, default_value = "site")]
    out: PathBuf,
    /// The URL the site will be served at, for absolute links in feeds.
    #[arg(long)]
    base_url: String,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let store = Store::new(&cli.data);
    let teams: Vec<Team> = store
        .read("teams.json")
        .context("run `fcp-collect teams` first")?;
    let people: Vec<Person> = store.read("people.json")?;
    let snapshots = store.snapshots()?;
    let (data, warnings) = fcp_ingest::build(&snapshots, teams, people);
    let warnings: Vec<String> = warnings.iter().map(ToString::to_string).collect();

    let mut base_url = cli.base_url;
    if !base_url.ends_with('/') {
        base_url.push('/');
    }
    let pages = fcp_site::render(&data, &warnings, &base_url, Timestamp::now())?;
    for page in &pages {
        let path = cli.out.join(&page.path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("creating {}", parent.display()))?;
        }
        std::fs::write(&path, &page.content)
            .with_context(|| format!("writing {}", path.display()))?;
    }
    eprintln!(
        "{} snapshots: {} issues, {} FCPs, {} warnings; wrote {} files to {}",
        snapshots.len(),
        data.issues.len(),
        data.fcps.len(),
        warnings.len(),
        pages.len(),
        cli.out.display()
    );
    Ok(())
}
