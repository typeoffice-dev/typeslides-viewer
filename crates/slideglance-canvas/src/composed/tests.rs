//! The picture while composing is the picture of the build after the commit: for each kind of
//! body, the slide's picture with the composed box laid over it equals, pixel for pixel, the
//! picture of the deck built with the source literal changed. Those tests run the canvas's own
//! pieces (the composed drawing, the box it reaches, the box's raster on the picture's grid) on
//! the test deck in `tests/composing`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use slideglance_doc::{DeckModel, ENTRY};
use slideglance_draw::{NodeKey, Rect as SlideRect};
use slideglance_font::{AppFonts, DirectorySource};
use slideglance_model::deck::Deck;
use slideglance_raster::{ImageCache, render_cached};
use slideglance_render::RenderOptions;
use slideglance_session::SlidesSession;
use typecore_doc::Files;
use typecore_render::boxes::element_boxes;
use typecore_session::Session;
use typecore_session::SourcePatch;
use typecore_text::editing::TextPos;

use super::{ComposedSlide, device_box, intersect, raster_box, wanted};
use crate::edit::{Composition, EditState, Words};
use crate::fonts::DeckFonts;
use crate::slide_drawn::{DrawnSlide, SlideDrawer, draw_slide, drawn_for};
use crate::slide_layout::slide_layout;
use slideglance_doc::read_folder;

const FILE: &str = "slides/bodies.tsx";

/// The files of the composing test deck.
pub(super) fn deck_files() -> Files {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/composing");
    read_folder(&root).unwrap()
}

/// The app font set's folder.
pub(super) fn font_dir() -> PathBuf {
    std::env::var_os("SLIDEGLANCE_FONTS").map(PathBuf::from).expect(
        "SLIDEGLANCE_FONTS names the app font set; run slideglance-builder's scripts/fetch-fonts.py",
    )
}

/// The composing test deck over the app font set, writable.
pub(super) fn session() -> Session {
    let app = Arc::new(AppFonts::new(DirectorySource::new(font_dir())).unwrap());
    Session::from_files(deck_files(), ENTRY, Some(app))
}

/// One composition: the text `text` composed at character `offset` of the paragraph written
/// as `literal` (its `paragraph` in the body of `key`, or of its cell `cell`).
#[derive(Clone, Copy)]
struct Case {
    key: &'static str,
    cell: Option<(usize, usize)>,
    paragraph: usize,
    literal: &'static str,
    offset: usize,
    /// The characters after `offset` the composition replaces (the selection it stands on).
    replaces: usize,
    /// Where a selection over paragraphs ends instead: the paragraph, the character, and that
    /// paragraph's literal.
    to: Option<(usize, usize, &'static str)>,
    text: &'static str,
}

/// The slide's pixels at `scale`, as the canvas's picture holds them.
fn picture(drawn: &DrawnSlide, scale: f64) -> (Vec<u8>, [usize; 2]) {
    let raster = render_cached(drawn.list(), drawn.rendered.faces.as_slice(), scale, None).unwrap();
    let size = [raster.width() as usize, raster.height() as usize];
    (raster.premultiplied().to_vec(), size)
}

fn drawn_of(deck: &Deck, fonts: &DeckFonts) -> Arc<DrawnSlide> {
    let options = RenderOptions {
        edit_geometry: true,
        ..fonts.options()
    };
    Arc::new(draw_slide(deck, 0, &options).unwrap())
}

/// What a composition of `case` shows and what its commit's build shows, at `scale`, over the
/// part `shown` of the slide (all of it for `None`): the picture while composing (the slide's
/// picture with the composed box laid over it), the picture after the commit, the picture
/// before it, the box rastered from the composed drawing and from the commit's drawing, and
/// where the box lies.
struct Pictures {
    composing: Vec<u8>,
    committed: Vec<u8>,
    before: Vec<u8>,
    composed_box: Vec<u8>,
    committed_box: Vec<u8>,
    size: [usize; 2],
    target: [usize; 4],
}

fn pictures(case: Case, scale: f64, shown: Option<SlideRect>) -> Pictures {
    let mut session = session();
    let deck = Arc::clone(&DeckModel::of(session.built().unwrap()).deck);
    let fonts = DeckFonts::new(&deck, session.files(), session.fonts()).unwrap();
    let options = RenderOptions {
        edit_geometry: true,
        ..fonts.options()
    };
    let base = drawn_of(&deck, &fonts);
    let layout = slide_layout(session.built().unwrap(), 0);
    let mut edit = EditState::default();
    let key = NodeKey::new(case.key).unwrap();
    let end = case.to.map_or(
        TextPos::new(case.paragraph, case.offset + case.replaces),
        |(paragraph, offset, _)| TextPos::new(paragraph, offset),
    );
    let mut words = Words::at(key, case.cell, end);
    words.anchor = TextPos::new(case.paragraph, case.offset);
    words.composition = Some(Composition {
        text: case.text.to_owned(),
        active: None,
    });
    edit.editing = Some(words);
    let mut composed = ComposedSlide::default();
    let drawn = composed
        .drawn(
            &SlideDrawer::new(&deck, &options),
            0,
            &base,
            drawn_for(&options),
            (wanted(&edit), layout.as_ref(), None),
        )
        .unwrap();
    // The boxes kept for the element drawn alone are the boxes of the slide's drawing.
    let outlined = element_boxes(drawn.list(), drawn.rendered.faces.as_slice()).unwrap();
    assert_eq!(drawn.boxes, outlined, "{}: element boxes", case.key);
    let (before, size) = picture(&base, scale);
    let (w, h) = base.size();
    let reach = composed.made.as_ref().and_then(|m| m.reach).unwrap();
    let shown = shown.unwrap_or(SlideRect::new(0.0, 0.0, w, h));
    let target = device_box(intersect(reach, shown).unwrap(), scale, size).unwrap();
    let patch = raster_box(
        drawn.list(),
        &*drawn,
        scale,
        target,
        &ImageCache::new(1 << 24),
    )
    .unwrap();
    let mut composing = before.clone();
    let width = target[2] - target[0];
    for y in target[1]..target[3] {
        let row = (y - target[1]) * width;
        for x in target[0]..target[2] {
            let to = (y * size[0] + x) * 4;
            let p = patch.pixels[row + x - target[0]];
            composing[to..to + 4].copy_from_slice(&p.to_array());
        }
    }
    // The commit: the literal changed in the source, built.
    let source = String::from_utf8(session.files().read(FILE).unwrap().to_vec()).unwrap();
    let byte = |literal: &str, offset: usize| {
        let at = source
            .find(&format!(">{literal}<"))
            .unwrap_or_else(|| panic!("the literal {literal}"))
            + 1;
        at + literal
            .char_indices()
            .nth(offset)
            .map_or(literal.len(), |(i, _)| i)
    };
    let to = case.to.map_or(
        byte(case.literal, case.offset + case.replaces),
        |(_, offset, literal)| byte(literal, offset),
    );
    session
        .edit(&[SourcePatch {
            file: FILE.into(),
            range: byte(case.literal, case.offset)..to,
            text: case.text.to_owned(),
        }])
        .unwrap();
    let built = Arc::clone(&DeckModel::of(session.built().unwrap()).deck);
    let fonts = DeckFonts::new(&built, session.files(), session.fonts()).unwrap();
    let after = drawn_of(&built, &fonts);
    let (committed, after_size) = picture(&after, scale);
    assert_eq!(after_size, size);
    let bytes = |image: egui::ColorImage| -> Vec<u8> {
        image.pixels.iter().flat_map(|p| p.to_array()).collect()
    };
    let committed_box = raster_box(
        after.list(),
        &*after,
        scale,
        target,
        &ImageCache::new(1 << 24),
    )
    .unwrap();
    Pictures {
        composing,
        committed,
        before,
        composed_box: bytes(patch),
        committed_box: bytes(committed_box),
        size,
        target,
    }
}

/// The pixels of `a` and `b` that differ by more than `by` in a channel, inside `area` (left,
/// top, right, bottom).
fn differing(a: &[u8], b: &[u8], size: [usize; 2], area: [usize; 4], by: u8) -> usize {
    (area[1]..area[3])
        .flat_map(|y| (area[0]..area[2]).map(move |x| (y * size[0] + x) * 4))
        .filter(|&i| (0..4).any(|c| a[i + c].abs_diff(b[i + c]) > by))
        .count()
}

/// How far a box rastered apart may stand from the same pixels of the whole picture, in levels
/// a channel. The raster engine holds device coordinates as `f32` from its target's corner, so
/// the box, drawn through a transform moved by whole pixels, rounds a coordinate on a finer
/// step wherever the move takes it below a power of two (or moves the engine's 4 px tiles
/// against it); an edge pixel's coverage can then round to the next level. Never more than
/// one: the slide of these tests differs in 5 pixels at scale 1 and 312 at scale 4 for a box
/// moved 64 px, every one by a single level.
const RASTER_LEVELS: u8 = 1;

/// Composing `case` shows, over the part of the slide shown, the picture its commit builds,
/// and the commit changes the picture there: the box rastered from the composed drawing is,
/// byte for byte, the box rastered the same way from the commit's drawing, and the slide's
/// picture with it laid over stands within [`RASTER_LEVELS`] of the commit's whole picture.
fn shows_the_commit(case: Case, scale: f64, shown: Option<SlideRect>) {
    let p = pictures(case, scale, shown);
    let area = p.target;
    let box_size = [area[2] - area[0], area[3] - area[1]];
    assert_eq!(
        differing(
            &p.composed_box,
            &p.committed_box,
            box_size,
            [0, 0, box_size[0], box_size[1]],
            0,
        ),
        0,
        "{} at {scale}: the composed box is the commit's box, exactly",
        case.key
    );
    assert!(
        differing(&p.before, &p.committed, p.size, area, RASTER_LEVELS) > 0,
        "{}: the commit changes the picture",
        case.key
    );
    assert_eq!(
        differing(&p.composing, &p.committed, p.size, area, RASTER_LEVELS),
        0,
        "{} at {scale}: the picture while composing is the commit's in the box",
        case.key
    );
    if shown.is_none() {
        assert_eq!(
            differing(
                &p.composing,
                &p.committed,
                p.size,
                [0, 0, p.size[0], p.size[1]],
                RASTER_LEVELS,
            ),
            0,
            "{} at {scale}: and everywhere else on the slide",
            case.key
        );
    }
}

const LATIN: Case = Case {
    key: "bodies/0",
    cell: None,
    paragraph: 0,
    literal: "Plain words here.",
    offset: 5,
    replaces: 0,
    to: None,
    text: "한글",
};

#[test]
fn hangul_composed_into_latin_words_is_the_commits_picture() {
    shows_the_commit(LATIN, 1.0, None);
}

#[test]
fn a_composition_in_hangul_words_is_the_commits_picture() {
    shows_the_commit(
        Case {
            paragraph: 1,
            literal: "한글 문단입니다.",
            offset: 2,
            text: "조합",
            ..LATIN
        },
        1.0,
        None,
    );
}

#[test]
fn the_picture_is_the_commits_at_four_times_and_scrolled() {
    shows_the_commit(LATIN, 4.0, None);
    // Scrolled so that only part of the box is shown: only that part is rastered.
    shows_the_commit(LATIN, 4.0, Some(SlideRect::new(60.0, 50.0, 400.0, 300.0)));
}

#[test]
fn a_composition_over_a_selection_is_the_commits_picture() {
    shows_the_commit(
        Case {
            offset: 6,
            replaces: 5,
            text: "조합",
            ..LATIN
        },
        1.0,
        None,
    );
}

#[test]
fn a_body_that_shrinks_to_fit_is_drawn_at_the_scale_the_build_wrote() {
    shows_the_commit(
        Case {
            key: "bodies/1",
            literal: "Two lines fill this box to the brim.",
            offset: 35,
            text: " 한글 문장이 더 들어와 글자가 줄어든다",
            ..LATIN
        },
        1.0,
        None,
    );
}

#[test]
fn a_shape_that_grows_to_its_text_is_drawn_at_the_height_the_build_wrote() {
    shows_the_commit(
        Case {
            key: "bodies/2",
            literal: "One line grows",
            offset: 14,
            text: " 두 줄로 늘어나는 글자",
            ..LATIN
        },
        1.0,
        None,
    );
}

#[test]
fn vertical_words_are_the_commits_picture_in_each_direction() {
    for (key, literal) in [
        ("bodies/3", "縦書きの文"),
        ("bodies/4", "세로 글자"),
        ("bodies/5", "竖排文字"),
    ] {
        shows_the_commit(
            Case {
                key,
                literal,
                offset: 2,
                text: "한자",
                ..LATIN
            },
            1.0,
            None,
        );
    }
}

#[test]
fn a_turned_box_is_the_commits_picture() {
    shows_the_commit(
        Case {
            key: "bodies/6",
            literal: "Turned words",
            offset: 6,
            text: " 한글",
            ..LATIN
        },
        2.0,
        None,
    );
}

#[test]
fn a_table_cell_is_the_commits_picture_and_its_row_grows_with_it() {
    shows_the_commit(
        Case {
            key: "bodies/7",
            cell: Some((0, 0)),
            literal: "Cell",
            offset: 4,
            text: " 한 줄을 넘어 행을 키우는 글자들",
            ..LATIN
        },
        1.0,
        None,
    );
}

#[test]
fn an_item_of_a_layout_box_is_the_commits_picture_where_its_size_holds() {
    shows_the_commit(
        Case {
            key: "bodies/8",
            literal: "Item words",
            offset: 4,
            text: " 한글",
            ..LATIN
        },
        1.0,
        None,
    );
}

#[test]
fn a_composition_over_two_paragraphs_joins_them_as_the_commit_does() {
    // The second paragraph is aligned right and spaced wider; the words left join the first.
    shows_the_commit(
        Case {
            key: "bodies/14",
            literal: "First words",
            offset: 5,
            to: Some((1, 6, "Second words")),
            text: "한",
            ..LATIN
        },
        1.0,
        None,
    );
}

#[test]
fn layout_items_that_fit_their_text_are_the_commits_picture() {
    // A layout item the build fits: shrinking to its box, growing to its words.
    for (key, literal) in [
        ("bodies/11", "Shrinking item"),
        ("bodies/12", "Growing item"),
    ] {
        shows_the_commit(
            Case {
                key,
                literal,
                offset: literal.chars().count(),
                text: " 한글 문장이 더 들어와 두 줄을 넘는다",
                ..LATIN
            },
            1.0,
            None,
        );
    }
}
