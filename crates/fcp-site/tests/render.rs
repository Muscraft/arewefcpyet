use std::collections::BTreeSet;
use std::path::Path;

use fcp_ingest::snapshot::IssueSnapshot;
use fcp_model::{Dataset, Team};
use snapbox::{Data, assert_data_eq, str};

/// The ingest fixtures, assembled as the site build does.
fn dataset() -> (Dataset, Vec<String>) {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fcp-ingest/tests");
    let read = |p: &Path| std::fs::read(p).unwrap();
    let teams: Vec<Team> = serde_json::from_slice(&read(&tests.join("teams.json"))).unwrap();
    let mut paths: Vec<_> = std::fs::read_dir(tests.join("fixtures"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    paths.sort();
    let snapshots: Vec<IssueSnapshot> = paths
        .iter()
        .map(|p| serde_json::from_slice(&read(p)).unwrap())
        .collect();
    let (data, warnings) = fcp_ingest::build(&snapshots, teams, Vec::new());
    (data, warnings.iter().map(ToString::to_string).collect())
}

fn render() -> Vec<fcp_site::Page> {
    let (data, warnings) = dataset();
    let base_url = "https://example.org/fcp/";
    fcp_site::render(
        &data,
        &warnings,
        base_url,
        "2026-12-15T00:00:00Z".parse().unwrap(),
    )
    .unwrap()
}

fn page(name: &str) -> String {
    let page = render()
        .into_iter()
        .find(|p| p.path == name)
        .unwrap_or_else(|| panic!("no page {name}"));
    String::from_utf8(page.content).unwrap()
}

fn expected(name: &str) -> Data {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots")
        .join(name.replace('/', "-"));
    Data::read_from(&path, None).raw()
}

#[test]
fn page_list() {
    let paths: Vec<String> = render().into_iter().map(|p| p.path).collect();
    assert_data_eq!(
        paths.join("\n"),
        str![[r#"
index.html
concerns.html
followup.html
process.html
about.html
teams/index.html
people/index.html
search.json
teams/T-cargo.html
teams/T-compiler.html
teams/T-lang.html
teams/T-libs.html
teams/T-libs-api.html
teams/T-rustdoc.html
people/0xpoe.html
people/alexcrichton.html
people/amanieu.html
people/arlosi.html
people/aturon.html
people/burntsushi.html
people/camelid.html
people/chrisdenton.html
people/craftspider.html
people/cramertj.html
people/davidtwco.html
people/dtolnay.html
people/eddyb.html
people/eh2406.html
people/ehuss.html
people/epage.html
people/estebank.html
people/fmease.html
people/guillaumegomez.html
people/jdonszelmann.html
people/jieyouxu.html
people/joshtriplett.html
people/jsha.html
people/jyn514.html
people/kimundi.html
people/kodraus.html
people/lolbinarycat.html
people/m-ou-se.html
people/manishearth.html
people/mark-simulacrum.html
people/muscraft.html
people/nemo157.html
people/nia-e.html
people/nikomatsakis.html
people/nnethercote.html
people/notriddle.html
people/nrc.html
people/oli-obk.html
people/ollie27.html
people/petrochenkov.html
people/pnkfelix.html
people/ranger-ross.html
people/scottmcm.html
people/sfackler.html
people/simonsapin.html
people/spastorino.html
people/tako8ki.html
people/the8472.html
people/thomcc.html
people/tmandry.html
people/traviscross.html
people/urgau.html
people/weihanglo.html
people/wesleywiser.html
people/withoutboats.html
people/yotamofek.html
fcp/rust-lang/rust/35428.html
fcp/rust-lang/rust/40062.html
fcp/rust-lang/rfcs/1892.html
fcp/rust-lang/rust/40062.html
fcp/rust-lang/rust/72688.html
fcp/rust-lang/rust/91759.html
fcp/rust-lang/cargo/13313.html
fcp/rust-lang/rust/136306.html
fcp/rust-lang/rust/146939.html
fcp/rust-lang/rust/156999.html
fcp/rust-lang/rust/157734.html
fcp/rust-lang/rust/165256.html
fcp/rust-lang/cargo/17858.html
feed.xml
teams/T-cargo.xml
teams/T-compiler.xml
teams/T-lang.xml
teams/T-libs.xml
teams/T-libs-api.xml
teams/T-rustdoc.xml
people/0xpoe.xml
people/alexcrichton.xml
people/amanieu.xml
people/arlosi.xml
people/aturon.xml
people/burntsushi.xml
people/camelid.xml
people/chrisdenton.xml
people/craftspider.xml
people/cramertj.xml
people/davidtwco.xml
people/dtolnay.xml
people/eddyb.xml
people/eh2406.xml
people/ehuss.xml
people/epage.xml
people/estebank.xml
people/fmease.xml
people/guillaumegomez.xml
people/jdonszelmann.xml
people/jieyouxu.xml
people/joshtriplett.xml
people/jsha.xml
people/jyn514.xml
people/kimundi.xml
people/kodraus.xml
people/lolbinarycat.xml
people/m-ou-se.xml
people/manishearth.xml
people/mark-simulacrum.xml
people/muscraft.xml
people/nemo157.xml
people/nia-e.xml
people/nikomatsakis.xml
people/nnethercote.xml
people/notriddle.xml
people/nrc.xml
people/oli-obk.xml
people/ollie27.xml
people/petrochenkov.xml
people/pnkfelix.xml
people/ranger-ross.xml
people/scottmcm.xml
people/sfackler.xml
people/simonsapin.xml
people/spastorino.xml
people/tako8ki.xml
people/the8472.xml
people/thomcc.xml
people/tmandry.xml
people/traviscross.xml
people/urgau.xml
people/weihanglo.xml
people/wesleywiser.xml
people/withoutboats.xml
people/yotamofek.xml
dataset.json
warnings.txt
style.css
site.js
favicon.svg
ferris.svg
fonts/AlfaSlabOne-Regular.latin.woff2
fonts/AlfaSlabOne-Regular.latin-ext.woff2
fonts/FiraMono-Regular.woff2
fonts/FiraSans-Regular.latin.woff2
fonts/FiraSans-Regular.latin-ext.woff2
fonts/FiraSans-SemiBold.latin.woff2
fonts/FiraSans-SemiBold.latin-ext.woff2
fonts/OFL.txt
"#]]
    );
}

#[test]
fn pages() {
    for name in [
        "index.html",
        "concerns.html",
        "process.html",
        "teams/T-cargo.html",
        "people/epage.html",
        "fcp/rust-lang/rust/91759.html",
        "teams/T-cargo.xml",
        "people/epage.xml",
    ] {
        assert_data_eq!(page(name), expected(name));
    }
}

#[test]
fn search_index() {
    let index: serde_json::Value = serde_json::from_str(&page("search.json")).unwrap();
    let mut out = String::new();
    for (key, rows) in index.as_object().unwrap() {
        for item in rows.as_array().unwrap() {
            assert!(item["href"].as_str().unwrap().ends_with(".html"));
        }
        out.push_str(&format!("{key}: {}\n", rows.as_array().unwrap().len()));
    }
    for f in index["fcps"].as_array().unwrap() {
        let field = |k: &str| f[k].as_str().unwrap().to_owned();
        out.push_str(&format!(
            "{} | {} | {} | {}\n",
            field("short"),
            field("status"),
            field("teams"),
            field("title"),
        ));
    }
    assert_data_eq!(
        out,
        str![[r#"
fcps: 12
people: 56
teams: 6
rust#165256 | in FCP | Language | Fix where clause parsing of type aliases & const items
cargo#17858 | in FCP | Cargo | min-publish-age: 1 yanked crate stales all unrelated crates
cargo#13313 | proposed | Cargo | Delegate `Cargo.toml` style guide to style team?
rust#91759 | proposed | Rustdoc | rustdoc: "Namespace" user-written Markdown headings
rust#156999 | cancelled | libs-api | Implement FusedIterator trait on StepBy if the underlying iterator is fused
rust#157734 | cancelled | libs-api | Stabilize `local_key_cell_update`
rust#136306 | finished | Library | Tracking Issue for NEON fp16 intrinsics
rust#146939 | finished | Library | Tracking Issue (take 2) for `more_float_constants`
rust#72688 | finished | libs-api | added .collect() into String from Box<str>
rust#40062 | finished | libs-api | Tracking issue for Vec::remove_item
rfcs#1892 | finished | Language, libs-api | Deprecate uninitialized in favor of a new MaybeUninit type
rust#35428 | finished | Library | Add `is_empty` function to `ExactSizeIterator`

"#]]
    );
}

/// Relative links that point at no rendered page.
#[test]
fn relative_links_resolve() {
    let pages = render();
    let paths: BTreeSet<&str> = pages.iter().map(|p| p.path.as_str()).collect();
    let mut broken = BTreeSet::new();
    for page in &pages {
        let Ok(content) = std::str::from_utf8(&page.content) else {
            continue;
        };
        let mut dir: Vec<&str> = page.path.split('/').collect();
        dir.pop();
        for attr in ["href=\"", "src=\"", "url(\""] {
            for (i, _) in content.match_indices(attr) {
                let rest = &content[i + attr.len()..];
                let link = &rest[..rest.find('"').unwrap()];
                if link.contains("://") || link.starts_with('#') {
                    continue;
                }
                let mut parts = dir.clone();
                let mut escaped = false;
                for seg in link.split('#').next().unwrap().split('/') {
                    match seg {
                        ".." => escaped |= parts.pop().is_none(),
                        "." | "" => {}
                        s => parts.push(s),
                    }
                }
                if escaped || !paths.contains(parts.join("/").as_str()) {
                    broken.insert(format!("{} -> {link}", page.path));
                }
            }
        }
    }
    let broken: Vec<_> = broken.into_iter().collect();
    assert_data_eq!(broken.join("\n"), str![]);
}

/// A team page's issues awaiting follow-up, with when each FCP finished.
#[test]
fn followup_order() {
    let page = page("teams/T-libs.html");
    let section = page
        .split(r#"<h2 id="followup">"#)
        .nth(1)
        .and_then(|s| s.split("</section>").next())
        .expect("a follow-up section");
    let rows: Vec<String> = section
        .split("<tr>")
        .skip(2)
        .map(|row| {
            let issue = row
                .split("</a>")
                .next()
                .unwrap()
                .rsplit('>')
                .next()
                .unwrap();
            let when = row
                .rsplit("<td ")
                .next()
                .unwrap()
                .split_once('>')
                .unwrap()
                .1;
            format!("{issue}  {}", when.split('<').next().unwrap())
        })
        .collect();
    assert_data_eq!(
        rows.join("\n"),
        str![[r#"
rust#35428  22 Nov 2016
rust#146939  24 Oct 2025
rust#136306  25 Oct 2025
"#]]
    );
}
