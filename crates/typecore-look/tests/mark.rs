//! The SlideGlance mark the web page assembles while it loads (`assets/slideglance-mark.svg`)
//! is the builder's design asset (`docs/design/assets/slideglance-mark.svg`, viewer.md 「에셋」)
//! byte for byte, viewer.md's asset table names it, and it holds the three slab groups the page
//! moves.

#[path = "common/viewer_md.rs"]
mod viewer_md;

#[test]
fn the_mark_is_the_design_asset() {
    let own = include_str!("../assets/slideglance-mark.svg");
    assert_eq!(own, viewer_md::design_file("assets/slideglance-mark.svg"));
    assert!(
        viewer_md::viewer_md().contains("`docs/design/assets/slideglance-mark.svg`"),
        "viewer.md's asset table names no slideglance-mark.svg"
    );
    for slab in ["sg-slab-bottom", "sg-slab-middle", "sg-slab-top"] {
        assert!(
            own.contains(&format!("id=\"{slab}\"")),
            "the mark has no {slab}"
        );
    }
}
