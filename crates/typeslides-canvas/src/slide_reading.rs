//! What a screen reader reads of a slide ([`Reading`]): the words and the alternative text of
//! its elements, in reading order.
//!
//! The reading order is the order of the slide's shape tree (`p:spTree`), which is the order
//! PowerPoint's 「읽는 순서」 pane numbers and its Tab key walks (PowerPoint 16.114 measured on
//! decks of shapes in scrambled tree order: placeholders hold their place in the tree, not the
//! title first); a group is one entry where it stands, its alternative text before its
//! members. An element marked hidden (`hidden`) or decorative (`adec:decorative`), and every
//! member of a hidden or decorative group, is not read. An element's alternative text is its
//! description (`descr`), else its title; its words are its paragraphs, a table's are its cells
//! row by row. Fields are read with the text the deck holds for them. An element with neither
//! alternative text nor words (an empty placeholder or text box, a picture, a connector, a
//! chart, a diagram, an embedded object) keeps its place and is read by its name, as the pane
//! lists it.
//!
//! The walk reads one slide's model and keeps nothing: an edit that changes the slide gives the
//! next frame's walk its new words, and no other slide is read.

use typecore_model::schema::a;
use typeslides_model::deck::{Deck, Slide};
use typeslides_model::schema::p;
use typeslides_render::outline_rows;

use typecore_canvas::reading::Reading;

/// An element a screen reader reads: where it stands in the slide's shape tree and what is read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElementReading {
    /// Its index in the shape tree, then in each group it stands in.
    pub at: Vec<usize>,
    pub reading: Reading,
}

/// What a screen reader reads of `slide`, in reading order.
#[must_use]
pub fn slide_reading(slide: &Slide) -> Vec<Reading> {
    let elements = elements_read(slide);
    elements.into_iter().map(|e| e.reading).collect()
}

/// The elements of `slide` a screen reader reads, in reading order.
#[must_use]
pub fn elements_read(slide: &Slide) -> Vec<ElementReading> {
    let mut out = Vec::new();
    if let Some(tree) = slide
        .slide
        .c_sld
        .as_ref()
        .and_then(|c| c.sp_tree.as_deref())
    {
        read_group(tree, &mut Vec::new(), &mut out);
    }
    out
}

/// What a screen reader reads of the slide at `index` as an outline lists it: the words of each
/// placeholder listed, in the outline's order; one with no words is left out.
pub(crate) fn outline_reading(deck: &Deck, index: usize) -> Vec<Reading> {
    let tree = deck
        .slides
        .get(index)
        .and_then(|s| s.slide.c_sld.as_deref())
        .and_then(|c| c.sp_tree.as_deref());
    let Some(tree) = tree else {
        return Vec::new();
    };
    let words = |at: usize| match tree.choice.get(at)? {
        p::GroupShapeChoiceChoice::Sp(sp) => sp.tx_body.as_deref().and_then(body_text),
        _ => None,
    };
    outline_rows(deck, index)
        .into_iter()
        .filter_map(|(at, ..)| words(at))
        .map(|text| Reading {
            alt: None,
            text: Some(text),
            name: None,
        })
        .collect()
}

fn read_group(group: &p::GroupShape, at: &mut Vec<usize>, out: &mut Vec<ElementReading>) {
    for (i, child) in group.choice.iter().enumerate() {
        at.push(i);
        match child {
            p::GroupShapeChoiceChoice::Sp(sp) => {
                let props = sp.nv_sp_pr.as_ref().and_then(|n| n.c_nv_pr.as_deref());
                push(out, at, props, sp.tx_body.as_deref().and_then(body_text));
            }
            p::GroupShapeChoiceChoice::GrpSp(inner) => {
                let props = inner
                    .nv_grp_sp_pr
                    .as_ref()
                    .and_then(|n| n.c_nv_pr.as_deref());
                if !skipped(props) {
                    push(out, at, props, None);
                    read_group(inner, at, out);
                }
            }
            p::GroupShapeChoiceChoice::GraphicFrame(frame) => {
                let props = frame
                    .nv_graphic_frame_pr
                    .as_ref()
                    .and_then(|n| n.c_nv_pr.as_deref());
                push(out, at, props, frame_text(frame));
            }
            p::GroupShapeChoiceChoice::CxnSp(cxn) => {
                let props = cxn.nv_cxn_sp_pr.as_ref().and_then(|n| n.c_nv_pr.as_deref());
                push(out, at, props, None);
            }
            p::GroupShapeChoiceChoice::Pic(pic) => {
                let props = pic.nv_pic_pr.as_ref().and_then(|n| n.c_nv_pr.as_deref());
                push(out, at, props, None);
            }
            p::GroupShapeChoiceChoice::ContentPart(_)
            | p::GroupShapeChoiceChoice::ContentPart14(_) => {}
        }
        at.pop();
    }
}

/// Adds the element at `at` whose properties are `props` and whose words are `text`, unless it is
/// hidden, decorative or has nothing to read, not even a name.
fn push(
    out: &mut Vec<ElementReading>,
    at: &[usize],
    props: Option<&a::NonVisualDrawingProps>,
    text: Option<String>,
) {
    if skipped(props) {
        return;
    }
    let alt = props.and_then(|p| {
        [p.descr.as_deref(), p.title.as_deref()]
            .into_iter()
            .flatten()
            .map(str::trim)
            .find(|s| !s.is_empty())
            .map(str::to_owned)
    });
    let name = match (&alt, &text) {
        (None, None) => props
            .and_then(|p| p.name.as_deref())
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(str::to_owned),
        _ => None,
    };
    let reading = Reading { alt, text, name };
    if reading.alt.is_some() || reading.text.is_some() || reading.name.is_some() {
        out.push(ElementReading {
            at: at.to_vec(),
            reading,
        });
    }
}

/// Whether the element is hidden or marked decorative.
fn skipped(props: Option<&a::NonVisualDrawingProps>) -> bool {
    let Some(props) = props else {
        return false;
    };
    if props.hidden == Some(true) {
        return true;
    }
    props.ext_lst.as_ref().is_some_and(|list| {
        list.ext.iter().any(|ext| {
            ext.decorative
                .as_ref()
                .is_some_and(|d| d.val != Some(false))
        })
    })
}

/// The words of a text body, a paragraph a line; `None` when it holds none.
fn body_text(body: &a::TextBody) -> Option<String> {
    let lines: Vec<String> = body
        .p
        .iter()
        .map(paragraph_text)
        .filter(|l| !l.trim().is_empty())
        .collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

fn paragraph_text(paragraph: &a::TextParagraph) -> String {
    let mut line = String::new();
    for run in &paragraph.choice {
        match run {
            a::TextParagraphChoiceChoice::R(r) => line.push_str(r.t.as_deref().unwrap_or("")),
            a::TextParagraphChoiceChoice::Fld(f) => line.push_str(f.t.as_deref().unwrap_or("")),
            a::TextParagraphChoiceChoice::Br(_) => line.push(' '),
            a::TextParagraphChoiceChoice::M(_) => {}
        }
    }
    line
}

/// The words of a table frame's cells, row by row; `None` for another frame or an empty table.
fn frame_text(frame: &p::GraphicalObjectFrame) -> Option<String> {
    let data = frame.graphic.as_ref()?.graphic_data.as_ref()?;
    let lines: Vec<String> = data
        .content
        .iter()
        .filter_map(|c| match c {
            a::GraphicalObjectDataContentChoice::Tbl(t) => Some(t),
            _ => None,
        })
        .flat_map(|t| &t.tr)
        .flat_map(|row| &row.tc)
        .filter(|cell| cell.h_merge != Some(true) && cell.v_merge != Some(true))
        .filter_map(|cell| cell.tx_body.as_deref().and_then(body_text))
        .collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn props(name: &str, descr: Option<&str>) -> Option<Box<a::NonVisualDrawingProps>> {
        Some(Box::new(a::NonVisualDrawingProps {
            name: Some(name.to_owned()),
            descr: descr.map(str::to_owned),
            ..Default::default()
        }))
    }

    fn text_shape(name: &str, lines: &[&str]) -> p::GroupShapeChoiceChoice {
        let p = lines
            .iter()
            .map(|l| a::TextParagraph {
                choice: vec![a::TextParagraphChoiceChoice::R(Box::new(
                    a::RegularTextRun {
                        t: Some((*l).to_owned()),
                        ..Default::default()
                    },
                ))],
                ..Default::default()
            })
            .collect();
        p::GroupShapeChoiceChoice::Sp(Box::new(p::Shape {
            nv_sp_pr: Some(Box::new(p::ShapeNonVisual {
                c_nv_pr: props(name, None),
                ..Default::default()
            })),
            tx_body: Some(Box::new(a::TextBody {
                p,
                ..Default::default()
            })),
            ..Default::default()
        }))
    }

    fn picture(name: &str, descr: &str, hidden: bool) -> p::GroupShapeChoiceChoice {
        let mut c_nv_pr = props(name, Some(descr));
        if let Some(p) = c_nv_pr.as_mut() {
            p.hidden = hidden.then_some(true);
        }
        p::GroupShapeChoiceChoice::Pic(Box::new(p::Picture {
            nv_pic_pr: Some(Box::new(p::PictureNonVisual {
                c_nv_pr,
                ..Default::default()
            })),
            ..Default::default()
        }))
    }

    fn slide(shapes: Vec<p::GroupShapeChoiceChoice>) -> Slide {
        Slide {
            key: "s1".to_owned(),
            layout: String::new(),
            slide: p::Slide {
                c_sld: Some(Box::new(p::CommonSlideData {
                    sp_tree: Some(Box::new(p::GroupShape {
                        choice: shapes,
                        ..Default::default()
                    })),
                    ..Default::default()
                })),
                ..Default::default()
            },
            rels: Vec::new(),
            theme_override: None,
            notes: None,
            comments: Vec::new(),
            comment_rels: Vec::new(),
            legacy_comments: Vec::new(),
        }
    }

    #[test]
    fn reads_the_shape_tree_in_order_without_hidden_elements() {
        let s = slide(vec![
            text_shape("Title", &["Quarterly results"]),
            picture("Chart picture", "Revenue rose 12%", false),
            picture("Hidden", "never read", true),
            text_shape("Body", &["First point", "", "Second point"]),
        ]);
        let spoken: Vec<String> = slide_reading(&s).iter().map(Reading::spoken).collect();
        assert_eq!(
            spoken,
            [
                "Quarterly results",
                "Revenue rose 12%",
                "First point\nSecond point"
            ]
        );
    }

    #[test]
    fn a_group_is_read_where_it_stands() {
        let group = p::GroupShapeChoiceChoice::GrpSp(Box::new(p::GroupShape {
            nv_grp_sp_pr: Some(Box::new(p::GroupShapeNonVisual {
                c_nv_pr: props("Group", Some("Two boxes")),
                ..Default::default()
            })),
            choice: vec![text_shape("A", &["inside"])],
            ..Default::default()
        }));
        let s = slide(vec![group, text_shape("B", &["after"])]);
        let spoken: Vec<String> = slide_reading(&s).iter().map(Reading::spoken).collect();
        assert_eq!(spoken, ["Two boxes", "inside", "after"]);
    }

    // The tests below follow decks measured in PowerPoint 16.114 (its 「읽는 순서」 pane's numbers
    // and its Tab key's walk over shapes written in scrambled tree order).

    fn marked(
        mut c_nv_pr: Option<Box<a::NonVisualDrawingProps>>,
        hidden: bool,
        decorative: bool,
    ) -> Option<Box<a::NonVisualDrawingProps>> {
        if let Some(p) = c_nv_pr.as_mut() {
            p.hidden = hidden.then_some(true);
            if decorative {
                p.ext_lst = Some(Box::new(a::NonVisualDrawingPropsExtensionList {
                    ext: vec![a::NonVisualDrawingPropsExtension {
                        decorative: Some(Box::new(typecore_model::schema::adec::Decorative {
                            val: Some(true),
                            ..Default::default()
                        })),
                        ..Default::default()
                    }],
                    ..Default::default()
                }));
            }
        }
        c_nv_pr
    }

    fn group(
        name: &str,
        descr: Option<&str>,
        hidden: bool,
        decorative: bool,
        members: Vec<p::GroupShapeChoiceChoice>,
    ) -> p::GroupShapeChoiceChoice {
        p::GroupShapeChoiceChoice::GrpSp(Box::new(p::GroupShape {
            nv_grp_sp_pr: Some(Box::new(p::GroupShapeNonVisual {
                c_nv_pr: marked(props(name, descr), hidden, decorative),
                ..Default::default()
            })),
            choice: members,
            ..Default::default()
        }))
    }

    /// How many elements the slide's shape tree holds at its top.
    fn at_top(s: &Slide) -> usize {
        let tree = s.slide.c_sld.as_ref().and_then(|c| c.sp_tree.as_ref());
        tree.map_or(0, |tree| tree.choice.len())
    }

    fn spoken(s: &Slide) -> Vec<String> {
        slide_reading(s).iter().map(Reading::spoken).collect()
    }

    /// Shapes written title last are read in the tree's order: a placeholder keeps its place
    /// (the pane numbered T1, BODY, TITLE, GRP, TBL, T6 as the tree holds them).
    #[test]
    fn a_title_written_late_is_read_late() {
        let s = slide(vec![
            text_shape("T1", &["T1-bottom-right"]),
            text_shape("BODY", &["BODY-text"]),
            text_shape("TITLE", &["TITLE-text"]),
            text_shape("T6", &["T6-top-left"]),
        ]);
        assert_eq!(
            spoken(&s),
            ["T1-bottom-right", "BODY-text", "TITLE-text", "T6-top-left"]
        );
    }

    /// A group is one entry, then its members in tree order, nested groups likewise (Tab walked
    /// GRP, G-second, G-first for a group whose members were written second then first).
    #[test]
    fn a_groups_members_follow_it_in_tree_order() {
        let inner = group(
            "GN2",
            Some("inner"),
            false,
            false,
            vec![text_shape("N2a", &["N2a-text"])],
        );
        let s = slide(vec![
            group(
                "GRP",
                Some("group alt"),
                false,
                false,
                vec![
                    text_shape("G2", &["G-second"]),
                    text_shape("G1", &["G-first"]),
                    inner,
                    text_shape("N3", &["N3-text"]),
                ],
            ),
            text_shape("LAST", &["LAST-text"]),
        ]);
        assert_eq!(
            spoken(&s),
            [
                "group alt",
                "G-second",
                "G-first",
                "inner",
                "N2a-text",
                "N3-text",
                "LAST-text"
            ]
        );
    }

    /// The pane leaves a decorative group out with its members (an accessibility node is
    /// decorative when it or an ancestor is) and numbers a hidden one; nothing of either is
    /// read, as the Tab key skips a hidden group with its members.
    #[test]
    fn a_decorative_or_hidden_group_is_not_read_with_its_members() {
        let s = slide(vec![
            text_shape("A", &["A"]),
            group(
                "GH",
                None,
                true,
                false,
                vec![text_shape("HC", &["HC-text"])],
            ),
            group(
                "GD",
                None,
                false,
                true,
                vec![text_shape("DC", &["DC-text"])],
            ),
            text_shape("B", &["B"]),
        ]);
        assert_eq!(spoken(&s), ["A", "B"]);
    }

    /// An element with neither alternative text nor words keeps its place in the order and is
    /// read by its name, as the pane lists an empty placeholder, an empty text box, a
    /// connector, a chart and a group without a description by name.
    #[test]
    fn an_element_without_words_is_read_by_its_name_in_its_place() {
        let connector = p::GroupShapeChoiceChoice::CxnSp(Box::new(p::Connector {
            nv_cxn_sp_pr: Some(Box::new(p::ConnectorNonVisual {
                c_nv_pr: props("CXN", None),
                ..Default::default()
            })),
            ..Default::default()
        }));
        let chart = p::GroupShapeChoiceChoice::GraphicFrame(Box::new(p::GraphicalObjectFrame {
            nv_graphic_frame_pr: Some(Box::new(p::GraphicalObjectFrameNonVisual {
                c_nv_pr: props("Chart ko-KR", None),
                ..Default::default()
            })),
            ..Default::default()
        }));
        let s = slide(vec![
            text_shape("EMPTYPH", &[]),
            text_shape("A", &["A-text"]),
            connector,
            group(
                "GN",
                None,
                false,
                false,
                vec![text_shape("N1", &["N1-text"])],
            ),
            chart,
            picture("PIC", "picture alt", false),
            text_shape("   ", &[]),
        ]);
        assert_eq!(
            spoken(&s),
            [
                "EMPTYPH",
                "A-text",
                "CXN",
                "GN",
                "N1-text",
                "Chart ko-KR",
                "picture alt"
            ]
        );
        let at: Vec<Vec<usize>> = elements_read(&s).into_iter().map(|e| e.at).collect();
        assert_eq!(
            at.last(),
            Some(&vec![at_top(&s) - 2]),
            "the last has nothing to read"
        );
        assert!(at.contains(&vec![3, 0]), "a member after its group: {at:?}");
        assert!(at.is_sorted(), "in the tree's order: {at:?}");
    }

    /// A shape marked decorative is left out whether it holds words, a description or nothing,
    /// and so is a decorative picture; a shape marked `val="0"` is not decorative.
    #[test]
    fn a_decorative_element_is_not_read_with_or_without_words() {
        let mut ornament = text_shape("ORNAMENT", &["ornament words"]);
        if let p::GroupShapeChoiceChoice::Sp(sp) = &mut ornament
            && let Some(nv) = sp.nv_sp_pr.as_mut()
        {
            nv.c_nv_pr = marked(nv.c_nv_pr.take(), false, true);
        }
        let mut still = text_shape("STILL", &["still read"]);
        if let p::GroupShapeChoiceChoice::Sp(sp) = &mut still
            && let Some(nv) = sp.nv_sp_pr.as_mut()
            && let Some(props) = nv.c_nv_pr.as_mut()
        {
            props.ext_lst = Some(Box::new(a::NonVisualDrawingPropsExtensionList {
                ext: vec![a::NonVisualDrawingPropsExtension {
                    decorative: Some(Box::new(typecore_model::schema::adec::Decorative {
                        val: Some(false),
                        ..Default::default()
                    })),
                    ..Default::default()
                }],
                ..Default::default()
            }));
        }
        let mut rule = picture("RULE", "a rule", false);
        if let p::GroupShapeChoiceChoice::Pic(pic) = &mut rule
            && let Some(nv) = pic.nv_pic_pr.as_mut()
        {
            nv.c_nv_pr = marked(nv.c_nv_pr.take(), false, true);
        }
        let s = slide(vec![
            text_shape("A", &["A"]),
            ornament,
            rule,
            still,
            text_shape("B", &["B"]),
        ]);
        assert_eq!(spoken(&s), ["A", "still read", "B"]);
    }

    /// The alternative text is the description; without one (or with a blank one) the title.
    #[test]
    fn the_alternative_text_is_the_description_then_the_title() {
        let titled = |name: &str, descr: Option<&str>, title: Option<&str>| {
            let mut props = props(name, descr);
            if let Some(p) = props.as_mut() {
                p.title = title.map(str::to_owned);
            }
            p::GroupShapeChoiceChoice::Pic(Box::new(p::Picture {
                nv_pic_pr: Some(Box::new(p::PictureNonVisual {
                    c_nv_pr: props,
                    ..Default::default()
                })),
                ..Default::default()
            }))
        };
        let s = slide(vec![
            titled("BOTH", Some("the description"), Some("the title")),
            titled("TITLE-ONLY", None, Some("only a title")),
            titled(
                "BLANK",
                Some("  "),
                Some("title behind a blank description"),
            ),
            titled("NEITHER", None, None),
        ]);
        assert_eq!(
            spoken(&s),
            [
                "the description",
                "only a title",
                "title behind a blank description",
                "NEITHER"
            ]
        );
    }

    /// A table is read cell by cell in row order, one line a cell, a merged-away cell skipped,
    /// its alternative text before its cells.
    #[test]
    fn a_table_is_read_row_by_row_a_line_per_cell() {
        let cell = |words: &str, h_merge: bool| a::TableCell {
            h_merge: h_merge.then_some(true),
            tx_body: Some(Box::new(a::TextBody {
                p: vec![a::TextParagraph {
                    choice: vec![a::TextParagraphChoiceChoice::R(Box::new(
                        a::RegularTextRun {
                            t: Some(words.to_owned()),
                            ..Default::default()
                        },
                    ))],
                    ..Default::default()
                }],
                ..Default::default()
            })),
            ..Default::default()
        };
        let table = a::Table {
            tr: vec![
                a::TableRow {
                    tc: vec![cell("Region", false), cell("Sales", false)],
                    ..Default::default()
                },
                a::TableRow {
                    tc: vec![cell("North", false), cell("hidden by the merge", true)],
                    ..Default::default()
                },
                a::TableRow {
                    tc: vec![cell("South", false), cell("7", false)],
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let frame = p::GroupShapeChoiceChoice::GraphicFrame(Box::new(p::GraphicalObjectFrame {
            nv_graphic_frame_pr: Some(Box::new(p::GraphicalObjectFrameNonVisual {
                c_nv_pr: props("TBL", Some("Sales by region")),
                ..Default::default()
            })),
            graphic: Some(Box::new(a::GraphicalObject {
                graphic_data: Some(Box::new(a::GraphicalObjectData {
                    content: vec![a::GraphicalObjectDataContentChoice::Tbl(Box::new(table))],
                    ..Default::default()
                })),
                ..Default::default()
            })),
            ..Default::default()
        }));
        let s = slide(vec![frame]);
        assert_eq!(
            spoken(&s),
            ["Sales by region\nRegion\nSales\nNorth\nSouth\n7"]
        );
    }
}
