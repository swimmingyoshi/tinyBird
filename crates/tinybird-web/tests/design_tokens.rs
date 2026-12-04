//! The browser pages wear the same palette as the desktop app.
//!
//! `docs/design-tokens.json` holds the colours once. The desktop checks its own
//! copy in `ui/theme.rs`; this checks the two places a page takes its colours
//! from: the `:root` block of `console.css`, which is what a page looks like
//! with scripting off, and the default theme in `theme.js`, which `applyTheme`
//! writes over it as soon as the page loads. Either one drifting is a page that
//! no longer matches the desktop.

use std::collections::HashMap;
use std::path::Path;

/// Each CSS custom property a page uses, and the shared token it carries.
const MAPPING: [(&str, &str); 7] = [
    ("--void", "ground"),
    ("--shell", "surface"),
    ("--rule", "rule"),
    ("--amber", "amber"),
    ("--teal", "teal"),
    ("--ink", "ink"),
    ("--dim", "dim"),
];

/// Tokens only the stylesheet defines: themes do not override them.
const STYLESHEET_ONLY: [(&str, &str); 4] = [
    ("--on-accent", "on-accent"),
    ("--good", "success"),
    ("--warn", "warning"),
    ("--bad", "danger"),
];

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()))
}

fn repo_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("crate sits two levels below the repository root")
}

fn assets() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/assets")
}

fn shared_tokens() -> HashMap<String, String> {
    let json: serde_json::Value =
        serde_json::from_str(&read(&repo_root().join("docs/design-tokens.json")))
            .expect("design-tokens.json parses");
    json["color"]
        .as_object()
        .expect("design-tokens.json has a color table")
        .iter()
        .map(|(name, value)| {
            (
                name.clone(),
                value.as_str().expect("colours are strings").to_lowercase(),
            )
        })
        .collect()
}

/// The value given to `name` inside the first `:root { ... }` block.
fn root_property(css: &str, name: &str) -> Option<String> {
    let start = css.find(":root {")?;
    let end = css[start..].find("\n}")? + start;
    let block = &css[start..end];
    let needle = format!("{name}:");
    let at = block.find(&needle)? + needle.len();
    let value = block[at..].split(';').next()?;
    Some(value.trim().to_lowercase())
}

/// The value given to `name` in the first theme's `tokens` object.
fn default_theme_token(js: &str, name: &str) -> Option<String> {
    let start = js.find("export const THEMES")?;
    let end = js[start..].find("\n  },")? + start;
    let theme = &js[start..end];
    let needle = format!("\"{name}\": \"");
    let at = theme.find(&needle)? + needle.len();
    let value = &theme[at..at + theme[at..].find('"')?];
    Some(value.to_lowercase())
}

#[test]
fn the_stylesheet_defaults_are_the_shared_palette() {
    let shared = shared_tokens();
    let css = read(&assets().join("console.css"));
    for (property, token) in MAPPING.iter().chain(STYLESHEET_ONLY.iter()) {
        assert_eq!(
            root_property(&css, property).as_ref(),
            shared.get(*token),
            "console.css {property} should be the shared {token} colour"
        );
    }
}

#[test]
fn the_default_theme_is_the_shared_palette() {
    let shared = shared_tokens();
    let js = read(&assets().join("theme.js"));
    for (property, token) in MAPPING {
        assert_eq!(
            default_theme_token(&js, property).as_ref(),
            shared.get(token),
            "theme.js default {property} should be the shared {token} colour"
        );
    }
}

#[test]
fn the_playroom_accent_is_the_theme_accent() {
    // The player page once had a mint accent of its own, so a page showed
    // amber, mint and teal at once. It follows the theme's amber now; a theme
    // that set it separately would bring the second accent back.
    let css = read(&assets().join("console.css"));
    assert_eq!(
        root_property(&css, "--play-accent").as_deref(),
        Some("var(--amber)")
    );
    assert!(
        !read(&assets().join("theme.js")).contains("--play-accent"),
        "themes take the playroom accent from --amber, not a value of their own"
    );
}

#[test]
fn only_console_css_defines_the_palette() {
    // site.css and playroom.css are served after console.css in one file, so
    // a colour defined again there silently wins over the shared one.
    for file in ["site.css", "playroom.css"] {
        let css = read(&assets().join(file));
        for (property, _) in MAPPING.iter().chain(STYLESHEET_ONLY.iter()) {
            assert!(
                root_property(&css, property).is_none(),
                "{file} redefines {property} in :root; set it in console.css"
            );
        }
    }
}

#[test]
fn the_add_on_stylesheets_take_every_colour_from_the_theme() {
    // These once carried their own green-and-navy set, so the Add-ons page
    // ignored the theme chosen on /play and kept a mint accent after the rest
    // of the site moved to amber. Shadows (#0006 and the like) are exempt:
    // they darken whatever is underneath, whichever theme that is.
    for file in ["addons.css", "workshop.css", "workshop-player.css"] {
        let css = read(&assets().join(file));
        let literals: Vec<&str> = css
            .match_indices('#')
            .map(|(at, _)| &css[at..])
            .filter(|rest| {
                let digits = rest[1..]
                    .chars()
                    .take_while(char::is_ascii_hexdigit)
                    .count();
                digits == 6
            })
            .map(|rest| &rest[..7])
            .collect();
        assert!(
            literals.is_empty(),
            "{file} has fixed colours {literals:?}; use the palette's custom properties"
        );
    }
}
