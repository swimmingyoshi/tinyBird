//! Every page wears the same shell: fonts, header, status pill and theme.
//!
//! The Add-ons page once had a bare "tinyBird" in a fallback font and no
//! status, and only /play applied the appearance chosen there, so the start
//! and add-on pages kept the default palette while the player wore another.
//! Each page's markup is hand-written, so this is what keeps them agreeing.
//! `nav_order.rs` covers the order of the header links.

use std::path::Path;

/// Every HTML page the server sends.
const PAGES: [&str; 4] = [
    "index.html",
    "play.html",
    "addons.html",
    "reader-guide.html",
];

const FONTS: &str = "https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600;700&family=Silkscreen:wght@400;700&family=IBM+Plex+Mono:wght@400;500;600&display=swap";

fn asset(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/assets")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("read {name}: {err}"))
}

/// The `src` of every `<script>` on the page, as asset file names.
fn scripts(html: &str) -> Vec<String> {
    html.match_indices("<script")
        .filter_map(|(at, _)| {
            let tag = &html[at..at + html[at..].find('>')?];
            let src = tag.split("src=\"/").nth(1)?;
            Some(src[..src.find('"')?].to_string())
        })
        .collect()
}

#[test]
fn every_page_loads_the_same_fonts() {
    for name in PAGES {
        assert!(
            asset(name).contains(FONTS),
            "{name} does not load the shared web fonts"
        );
    }
}

#[test]
fn every_page_has_the_full_header() {
    for name in PAGES {
        let html = asset(name);
        let start = html
            .find("<header class=\"bar\"")
            .unwrap_or_else(|| panic!("{name} has no header bar"));
        let header = &html[start..start + html[start..].find("</header>").expect("closed")];
        for part in [
            "class=\"bar__glyph\"",
            "class=\"bar__nav\"",
            "id=\"link-state\"",
            "id=\"link-label\"",
        ] {
            assert!(header.contains(part), "{name}'s header is missing {part}");
        }
    }
}

#[test]
fn every_page_applies_the_stored_appearance() {
    for name in PAGES {
        let html = asset(name);
        let mounted = scripts(&html)
            .iter()
            .any(|script| asset(script).contains("mountTheme()"));
        assert!(
            mounted,
            "{name} never calls mountTheme(), so it ignores the theme chosen on /play"
        );
    }
}

#[test]
fn the_reader_guide_links_back_to_a_page_that_exists() {
    let html = asset("reader-guide.html");
    assert!(html.contains("href=\"/addons#workshop\""));
    for gone in ["Community", "Publish", "community release"] {
        assert!(
            !html.contains(gone),
            "the reader guide still mentions the hosted site's {gone:?}"
        );
    }
}
