//! Renders the static site from a [`Dataset`].
//!
//! Rendering is pure: the same dataset and clock give the same pages.

mod fmt;
mod pages;

use fcp_model::Dataset;
use jiff::Timestamp;

/// One output file, at a path relative to the site root.
pub struct Page {
    pub path: String,
    pub content: String,
}

/// The site's stylesheet, served as `style.css`.
pub const STYLE: &str = include_str!("../static/style.css");

/// The site's script, served as `site.js`.
///
/// Pages work without it; it adds search and filtering.
pub const SCRIPT: &str = include_str!("../static/site.js");

/// Renders every page.
///
/// `now` decides ages and countdowns,
/// so it should be the build time rather than the data's `as_of`.
pub fn render(data: &Dataset, now: Timestamp) -> anyhow::Result<Vec<Page>> {
    let mut pages = pages::render(data, now)?;
    pages.push(Page {
        path: "style.css".to_owned(),
        content: STYLE.to_owned(),
    });
    pages.push(Page {
        path: "site.js".to_owned(),
        content: SCRIPT.to_owned(),
    });
    Ok(pages)
}
