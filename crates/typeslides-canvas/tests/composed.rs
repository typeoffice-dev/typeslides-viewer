//! The picture while composing is the picture of the build after the commit: for each kind of
//! body, the canvas in edit mode showing a composition of the test deck in `tests/composing`
//! shows, within [`SCREEN_LEVELS`], what it shows of the deck built with the source literal
//! changed; and the composed drawing's element boxes are the ones its display list outlines.
//! The box's own target and raster are the canvas's, proved byte for byte by its unit tests.

use crate::screen;

use egui::vec2;
use screen::{SCREEN_LEVELS, differing, enter, preedit, screen, session};
use typecore_canvas::{Composition, DrawnFor, PageDrawer, PageDrawing, Words, Zoom};
use typecore_draw::{NodeKey, Rect as PageRect};
use typecore_render::boxes::element_boxes;
use typecore_render::element_style::Composing;
use typecore_render::text::Composed;
use typecore_session::SourcePatch;
use typecore_text::editing::TextPos;
use typeslides_canvas::{DeckFonts, SlideCache, SlideDrawer, slide_layout};
use typeslides_doc::DeckModel;
use typeslides_render::RenderOptions;

const FILE: &str = "slides/bodies.tsx";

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

impl Case {
    /// The words edited, their selection where the composition stands.
    fn entered(self) -> Words {
        let mut words = self.words();
        words.composition = None;
        words
    }

    /// The words edited, with the composition over their selection.
    fn words(self) -> Words {
        let key = NodeKey::new(self.key).unwrap();
        let end = self.to.map_or(
            TextPos::new(self.paragraph, self.offset + self.replaces),
            |(paragraph, offset, _)| TextPos::new(paragraph, offset),
        );
        let mut words = Words::at(key, self.cell, end);
        words.anchor = TextPos::new(self.paragraph, self.offset);
        words.composition = Some(Composition {
            text: self.text.to_owned(),
            active: None,
        });
        words
    }
}

/// The element boxes the composed drawing of `case` keeps are the boxes its display list
/// outlines: the composition drawn alone ([`PageDrawer::compose`]) and put into the slide's
/// drawing ([`PageDrawing::with_elements`]), as the canvas composes it.
fn keeps_the_boxes(case: Case) {
    let session = session();
    let built = session.built().unwrap();
    let deck = &DeckModel::of(built).deck;
    let fonts = DeckFonts::new(deck, session.files(), session.fonts()).unwrap();
    let options = RenderOptions {
        edit_geometry: true,
        ..fonts.options()
    };
    let asked = DrawnFor {
        edit: true,
        ..DrawnFor::default()
    };
    let base = SlideCache::default().drawn(deck, 0, &options).unwrap();
    let words = case.words();
    let edits = [Composed {
        range: words.selection(),
        text: case.text,
    }];
    let layout = slide_layout(built, 0);
    let composing = Composing {
        key: case.key,
        cell: case.cell,
        edits: &edits,
        refit: layout.as_ref().is_some_and(|l| l.refits(&words.key)),
        crop: None,
    };
    let alone = SlideDrawer::new(deck, &options)
        .compose(0, &composing, asked)
        .unwrap()
        .expect("the element is drawn alone");
    let drawn = base.with_elements(&[(case.key.to_owned(), alone)]).unwrap();
    let outlined = element_boxes(drawn.list(), drawn.faces()).unwrap();
    assert_eq!(drawn.boxes, outlined, "{}: element boxes", case.key);
}

/// Composing `case` shows, over the part of the slide shown at `scale` (scrolled to `shown`'s
/// corner when given), the picture its commit builds, and the commit changes the picture: the
/// screen while composing stands within [`SCREEN_LEVELS`] of the screen after the commit
/// everywhere, and the screen before differs from it.
fn shows_the_commit(case: Case, scale: f64, shown: Option<PageRect>) {
    keeps_the_boxes(case);
    let pan = shown.map_or(vec2(0.0, 0.0), |r| {
        vec2((r.x * scale) as f32, (r.y * scale) as f32)
    });
    let mut h = screen(session(), 0, Zoom::Scale(scale as f32), pan);
    h.run();
    let before = h.render().unwrap();
    enter(&mut h, case.entered());
    let composed = h.state().canvas.compose_work().composed;
    preedit(&mut h, case.text);
    assert_eq!(
        h.state()
            .canvas
            .edit
            .editing
            .as_ref()
            .and_then(|w| w.composition.as_ref())
            .map(|c| c.text.as_str()),
        Some(case.text),
        "{}: the composition stands",
        case.key
    );
    assert_eq!(
        h.state().canvas.compose_work().composed - composed,
        1,
        "{}: the element is drawn again alone, once",
        case.key
    );
    let composing = h.render().unwrap();
    // The commit: the literal changed in the source, built.
    let source = String::from_utf8(h.state().session.files().read(FILE).unwrap().to_vec()).unwrap();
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
    let from = byte(case.literal, case.offset);
    h.state_mut()
        .session
        .edit(&[SourcePatch {
            file: FILE.into(),
            range: from..to,
            text: case.text.to_owned(),
        }])
        .unwrap();
    h.state_mut().rebuilt();
    h.run();
    let committed = h.render().unwrap();
    assert!(
        differing(&before, &committed, SCREEN_LEVELS) > 0,
        "{}: the commit changes the picture",
        case.key
    );
    assert_eq!(
        differing(&composing, &committed, SCREEN_LEVELS),
        0,
        "{} at {scale}: the picture while composing is the commit's, in the box and everywhere else",
        case.key
    );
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
    shows_the_commit(LATIN, 4.0, Some(PageRect::new(60.0, 50.0, 400.0, 300.0)));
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
