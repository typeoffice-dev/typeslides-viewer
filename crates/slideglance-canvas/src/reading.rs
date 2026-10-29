//! What a screen reader reads of a slide: the words and the alternative text of its elements,
//! in reading order.
//!
//! The reading order is the order of the slide's shape tree (`p:spTree`), which is the order
//! PowerPoint's 「읽기 순서」 pane lists and a screen reader reads; a group is read where it
//! stands, its alternative text before its members. An element marked hidden (`hidden`) or
//! decorative (`adec:decorative`) is not read. An element's alternative text is its
//! description (`descr`), else its title; its words are its paragraphs, a table's are its cells
//! row by row. Fields are read with the text the deck holds for them.
//!
//! The walk reads one slide's model and keeps nothing: an edit that changes the slide gives the
//! next frame's walk its new words, and no other slide is read.

use slideglance_model::deck::Slide;
use slideglance_model::schema::{a, p};

/// One element of a slide as a screen reader reads it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reading {
    /// The element's alternative text.
    pub alt: Option<String>,
    /// The element's words, a paragraph or a table cell a line.
    pub text: Option<String>,
}

impl Reading {
    /// What is read: the alternative text, then the words, a line each.
    #[must_use]
    pub fn spoken(&self) -> String {
        [self.alt.as_deref(), self.text.as_deref()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// The elements of `slide` a screen reader reads, in reading order.
#[must_use]
pub fn slide_reading(slide: &Slide) -> Vec<Reading> {
    let mut out = Vec::new();
    if let Some(tree) = slide
        .slide
        .c_sld
        .as_ref()
        .and_then(|c| c.sp_tree.as_deref())
    {
        read_group(tree, &mut out);
    }
    out
}

fn read_group(group: &p::GroupShape, out: &mut Vec<Reading>) {
    for child in &group.choice {
        match child {
            p::GroupShapeChoiceChoice::Sp(sp) => {
                let props = sp.nv_sp_pr.as_ref().and_then(|n| n.c_nv_pr.as_deref());
                push(out, props, sp.tx_body.as_deref().and_then(body_text));
            }
            p::GroupShapeChoiceChoice::GrpSp(inner) => {
                let props = inner
                    .nv_grp_sp_pr
                    .as_ref()
                    .and_then(|n| n.c_nv_pr.as_deref());
                if skipped(props) {
                    continue;
                }
                push(out, props, None);
                read_group(inner, out);
            }
            p::GroupShapeChoiceChoice::GraphicFrame(frame) => {
                let props = frame
                    .nv_graphic_frame_pr
                    .as_ref()
                    .and_then(|n| n.c_nv_pr.as_deref());
                push(out, props, frame_text(frame));
            }
            p::GroupShapeChoiceChoice::CxnSp(cxn) => {
                let props = cxn.nv_cxn_sp_pr.as_ref().and_then(|n| n.c_nv_pr.as_deref());
                push(out, props, None);
            }
            p::GroupShapeChoiceChoice::Pic(pic) => {
                let props = pic.nv_pic_pr.as_ref().and_then(|n| n.c_nv_pr.as_deref());
                push(out, props, None);
            }
            p::GroupShapeChoiceChoice::ContentPart(_)
            | p::GroupShapeChoiceChoice::ContentPart14(_) => {}
        }
    }
}

/// Adds the element whose properties are `props` and whose words are `text`, unless it is
/// hidden, decorative or has nothing to read.
fn push(out: &mut Vec<Reading>, props: Option<&a::NonVisualDrawingProps>, text: Option<String>) {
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
    let reading = Reading { alt, text };
    if reading.alt.is_some() || reading.text.is_some() {
        out.push(reading);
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
}
