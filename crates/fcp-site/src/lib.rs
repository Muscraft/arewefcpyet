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

macro_rules! font {
    ($name:literal) => {
        ($name, include_bytes!(concat!("../static/fonts/", $name)))
    };
}

/// The Rust theme's fonts, from blog.rust-lang.org, served under `fonts/`
/// with their licence, so the theme needs no third-party request.
const FONTS: &[(&str, &[u8])] = &[
    font!("AlfaSlabOne-Regular.latin.woff2"),
    font!("AlfaSlabOne-Regular.latin-ext.woff2"),
    font!("FiraSans-Regular.latin.woff2"),
    font!("FiraSans-Regular.latin-ext.woff2"),
    font!("FiraSans-SemiBold.latin.woff2"),
    font!("FiraSans-SemiBold.latin-ext.woff2"),
    font!("OFL.txt"),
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
    pages.extend(FONTS.iter().map(|(name, bytes)| Page {
        path: format!("fonts/{name}"),
        content: bytes.to_vec(),
    }));
    Ok(pages)
}
