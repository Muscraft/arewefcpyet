use std::path::PathBuf;

use anyhow::Context as _;
use clap::Parser;
use fcp_model::{Dataset, SCHEMA_VERSION};
use jiff::Timestamp;

/// Renders the static site from a dataset.
#[derive(Parser)]
#[command(version)]
struct Cli {
    /// The dataset `fcp-collect build` wrote.
    #[arg(long, default_value = "data/dataset.json")]
    dataset: PathBuf,
    /// Where to write the site. Existing files are overwritten, not removed.
    #[arg(long, default_value = "site")]
    out: PathBuf,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let bytes = std::fs::read(&cli.dataset)
        .with_context(|| format!("reading {}", cli.dataset.display()))?;
    let data: Dataset = serde_json::from_slice(&bytes)
        .with_context(|| format!("decoding {}", cli.dataset.display()))?;
    anyhow::ensure!(
        data.schema_version == SCHEMA_VERSION,
        "dataset schema {} is not the supported {SCHEMA_VERSION}",
        data.schema_version
    );

    let pages = fcp_site::render(&data, Timestamp::now())?;
    for page in &pages {
        let path = cli.out.join(&page.path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("creating {}", parent.display()))?;
        }
        std::fs::write(&path, &page.content)
            .with_context(|| format!("writing {}", path.display()))?;
    }
    eprintln!("wrote {} pages to {}", pages.len(), cli.out.display());
    Ok(())
}
