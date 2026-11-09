//! The web page's loading display and the browsers it needs (viewer.md 「상태와 문구」 웹), held
//! to the page's own source: the page is a static file the build fills in, so what it states
//! can be read from it. The browser end of each rule is the end-to-end scenario `web/loading`.

#[path = "../../slideglance-look/tests/common/viewer_md.rs"]
mod viewer_md;

use std::path::Path;

fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

fn page() -> String {
    std::fs::read_to_string(root().join("apps/web/index.html")).expect("the web page")
}

/// The row of viewer.md's table that starts with `| <name> |`.
fn row(name: &str) -> String {
    viewer_md::viewer_md()
        .lines()
        .find(|l| l.starts_with(&format!("| {name} |")))
        .unwrap_or_else(|| panic!("viewer.md has no row {name}"))
        .to_owned()
}

/// The element of the page whose tag opens with `<tag ... id="id"`.
fn tag(html: &str, id: &str) -> String {
    let at = html
        .find(&format!("id=\"{id}\""))
        .unwrap_or_else(|| panic!("the page has no #{id}"));
    let start = html[..at].rfind('<').expect("a tag opens");
    let end = at + html[at..].find('>').expect("a tag closes");
    html[start..=end].to_owned()
}

/// The bar is a progress indicator, the stage sentence is read each time it changes, and the mark
/// and the empty frame are hidden from screen readers.
#[test]
fn the_loading_bar_is_a_progress_indicator_and_the_mark_and_frame_are_hidden_from_readers() {
    let html = page();
    let bar = tag(&html, "loading-bar");
    assert!(bar.contains("role=\"progressbar\""), "{bar}");
    assert!(bar.contains("aria-valuemin=\"0\"") && bar.contains("aria-valuemax=\"100\""));
    assert!(tag(&html, "loading-stage").contains("aria-live=\"polite\""));
    assert!(tag(&html, "loading-mark").contains("aria-hidden=\"true\""));
    for frame in ["page-bar", "toolbar", "list", "status"] {
        let at = html
            .find(&format!("class=\"frame {frame}\""))
            .unwrap_or_else(|| panic!("no {frame} frame"));
        let end = at + html[at..].find('>').unwrap();
        assert!(
            html[at..end].contains("aria-hidden=\"true\""),
            "the {frame} frame is read out"
        );
    }
}

/// The mark is the smaller of 40% of the page's short side and 160, the page reads the theme
/// from the settings in local storage before it draws, and every colour viewer.md names for the
/// display is in the page.
#[test]
fn the_display_is_drawn_as_viewer_md_gives_it_in_the_theme_the_settings_chose() {
    let html = page();
    assert!(
        html.contains("#loading-mark { position: relative; width: min(40vmin, 160px);"),
        "the mark's width"
    );
    let script = html.find("localStorage.getItem(\"SlideGlance/settings.json\")");
    let body = html.find("<body>").expect("a body");
    assert!(
        script.is_some_and(|s| s < body),
        "the theme is read before the body is drawn"
    );
    assert!(html.contains("stored.appearance === \"light\" || stored.appearance === \"dark\""));
    assert!(
        html.contains("prefers-color-scheme: dark"),
        "otherwise the system chooses"
    );
    assert!(html.contains("prefers-reduced-motion: reduce"));
    let doc = row("불러오는 중의 모양");
    let lower = html.to_lowercase();
    let mut colours = 0;
    for part in doc.split('`') {
        if part.len() == 7
            && part.starts_with('#')
            && part[1..].chars().all(|c| c.is_ascii_hexdigit())
        {
            colours += 1;
            assert!(
                lower.contains(&part.to_lowercase()),
                "viewer.md's {part} is not in the page"
            );
        }
    }
    assert!(colours >= 15, "{colours} colours read from viewer.md");
}

/// The total is the response's length when the bytes come as they are and the size the build
/// wrote when they were compressed on the way; the counted bytes are handed on as they arrive,
/// to be compiled while they download when the module is served as a module.
#[test]
fn the_bar_counts_the_bytes_it_hands_on_to_be_compiled_as_they_arrive() {
    let html = page();
    assert!(html.contains("const total = !encoded && length > 0 ? length : loading.moduleBytes;"));
    assert!(html.contains("response.headers.get(\"content-encoding\")"));
    assert!(html.contains("response.headers.get(\"content-length\")"));
    assert!(
        html.contains("controller.enqueue(chunk);"),
        "the bytes go on unchanged"
    );
    assert!(
        html.contains("loading.received(got, total);"),
        "and are counted against that total"
    );
    assert!(html.contains("application/wasm"));
    assert!(
        html.contains("const module_or_path = streams ? body : await body.arrayBuffer();"),
        "the response itself is given to the module's loader, which compiles it as it arrives"
    );
    assert!(
        html.contains("__MODULE_BYTES__"),
        "the size the build writes"
    );
}

/// The page reads the module from a relative path with no import map, and the module is built
/// with the features the supported browsers all have.
#[test]
fn the_page_needs_no_import_map_and_the_module_asks_for_the_features_of_the_listed_browsers() {
    let html = page();
    assert!(!html.contains("importmap"), "no import map");
    assert!(html.contains("import(\"./slideglance-viewer-web.js\")"));
    assert!(html.contains("new URL(\"./slideglance-viewer-web_bg.wasm\", import.meta.url)"));
    let doc = row("지원 브라우저");
    let build = std::fs::read_to_string(root().join("scripts/build-web.sh")).unwrap();
    assert!(build.contains("target-feature=+simd128"));
    for (named, flag) in [
        ("simd128", "--enable-simd"),
        ("reference-types", "--enable-reference-types"),
        ("bulk-memory", "--enable-bulk-memory"),
        ("multivalue", "--enable-multivalue"),
        ("sign-ext", "--enable-sign-ext"),
        ("nontrapping-fptoint", "--enable-nontrapping-float-to-int"),
    ] {
        assert!(doc.contains(named), "viewer.md names {named}");
        assert!(
            build
                .split(|c: char| c.is_whitespace() || c == '(' || c == ')')
                .any(|word| word == flag),
            "the build does not enable {named}"
        );
    }
}
