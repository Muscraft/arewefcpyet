//! Renders the static site from a [`Dataset`].
//!
//! Rendering is pure: the same dataset and clock give the same pages.

mod feed;
mod fmt;
mod pages;

use fcp_model::Dataset;
use jiff::Timestamp;

/// One output file, at a path relative to the site root.
pub struct Page {
    pub path: String,
    pub content: Vec<u8>,
}

/// The site's stylesheet, served as `style.css`.
pub const STYLE: &str = include_str!("../static/style.css");

/// The site's script, served as `site.js`.
///
/// Pages work without it; it adds search and filtering.
pub const SCRIPT: &str = include_str!("../static/site.js");

macro_rules! asset {
    ($path:literal) => {
        ($path, include_bytes!(concat!("../static/", $path)))
    };
}

/// Files served as they are: Ferris, and the Rust theme's fonts with their licence.
const ASSETS: &[(&str, &[u8])] = &[
    asset!("ferris.svg"),
    asset!("fonts/AlfaSlabOne-Regular.latin.woff2"),
    asset!("fonts/AlfaSlabOne-Regular.latin-ext.woff2"),
    asset!("fonts/FiraSans-Regular.latin.woff2"),
    asset!("fonts/FiraSans-Regular.latin-ext.woff2"),
    asset!("fonts/FiraSans-SemiBold.latin.woff2"),
    asset!("fonts/FiraSans-SemiBold.latin-ext.woff2"),
    asset!("fonts/OFL.txt"),
];

/// Renders every page and feed, and publishes `data` and `warnings` beside them
/// as `dataset.json` and `warnings.txt`.
///
/// `base_url` is where the site will be served, ending in `/`;
/// feeds need it for absolute links.
/// `now` decides ages and countdowns,
/// so it should be the build time rather than the data's `as_of`.
pub fn render(
    data: &Dataset,
    warnings: &[String],
    base_url: &str,
    now: Timestamp,
) -> anyhow::Result<Vec<Page>> {
    let mut pages = pages::render(data, now)?;
    pages.extend(feed::render(data, base_url)?);
    let mut dataset = serde_json::to_string_pretty(data)?;
    dataset.push('\n');
    pages.push(Page {
        path: "dataset.json".to_owned(),
        content: dataset.into_bytes(),
    });
    let mut warnings = warnings.to_vec();
    warnings.sort();
    pages.push(Page {
        path: "warnings.txt".to_owned(),
        content: warnings
            .iter()
            .map(|w| format!("{w}\n"))
            .collect::<String>()
            .into_bytes(),
    });
    pages.push(Page {
        path: "style.css".to_owned(),
        content: STYLE.into(),
    });
    pages.push(Page {
        path: "site.js".to_owned(),
        content: SCRIPT.into(),
    });
    pages.extend(ASSETS.iter().map(|(path, bytes)| Page {
        path: (*path).to_owned(),
        content: bytes.to_vec(),
    }));
    Ok(pages)
}
