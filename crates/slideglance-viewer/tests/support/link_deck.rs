//! The deck the link tests and the link frames press: the canvas's test deck exported to PPTX
//! with a shape over the whole of its first slide that carries a link.

use std::io::{Cursor, Read, Write};
use std::path::Path;

use slideglance_doc::{ENTRY, export_pptx, read_folder};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use super::common;

/// The package whose first slide is covered by a rectangle with `attributes` on its
/// `a:hlinkClick`, and `relationship` added to the slide's relationships.
/// `package` with each of its entries passed through `edit` (its name and bytes).
pub fn rewrite(package: Vec<u8>, mut edit: impl FnMut(&str, Vec<u8>) -> Vec<u8>) -> Vec<u8> {
    let mut zip = ZipArchive::new(Cursor::new(package)).expect("a package");
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).expect("an entry");
        let name = entry.name().expect("a name").into_owned();
        let mut data = Vec::new();
        entry.read_to_end(&mut data).expect("read");
        let data = edit(&name, data);
        out.start_file(
            name,
            SimpleFileOptions::default().compression_method(CompressionMethod::Stored),
        )
        .expect("an entry");
        out.write_all(&data).expect("written");
    }
    out.finish().expect("a package").into_inner()
}

/// The canvas's test deck exported to PPTX.
pub fn exported() -> Vec<u8> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../slideglance-canvas/tests/deck");
    let files = read_folder(&folder).expect("the deck reads");
    export_pptx(&files, ENTRY, Some(&common::app_fonts())).expect("exported")
}

/// The package whose first slide is covered by a rectangle with `attributes` on its
/// `a:hlinkClick`, and `relationship` added to the slide's relationships.
pub fn link_package(attributes: &str, relationship: Option<&str>) -> Vec<u8> {
    rewrite(exported(), |name, data| {
        let mut data = data;
        if name == "ppt/slides/slide1.xml" {
            let cover = format!(
                r#"<p:sp><p:nvSpPr><p:cNvPr id="900" name="link"><a:hlinkClick xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" {attributes}/></p:cNvPr><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="12192000" cy="6858000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="FFFFFF"><a:alpha val="1000"/></a:srgbClr></a:solidFill></p:spPr></p:sp></p:spTree>"#
            );
            let text = String::from_utf8(data).expect("utf-8");
            assert!(text.contains("</p:spTree>"), "a shape tree");
            data = text.replacen("</p:spTree>", &cover, 1).into_bytes();
        }
        if let (Some(relationship), "ppt/slides/_rels/slide1.xml.rels") = (relationship, name) {
            let text = String::from_utf8(data).expect("utf-8");
            data = text
                .replacen(
                    "</Relationships>",
                    &format!("{relationship}</Relationships>"),
                    1,
                )
                .into_bytes();
        }
        data
    })
}

/// `package` with a presentation properties part (`ppt/presProps.xml`) holding `children`, the
/// package having none: its content type, the presentation's relationship to it and the part.
pub fn with_presentation_properties(package: Vec<u8>, children: &str) -> Vec<u8> {
    let mut found = false;
    let package = rewrite(package, |name, data| {
        found |= name == "ppt/presProps.xml";
        let text = |data: Vec<u8>| String::from_utf8(data).expect("utf-8");
        match name {
            "[Content_Types].xml" => text(data)
                .replacen(
                    "</Types>",
                    r#"<Override PartName="/ppt/presProps.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presProps+xml"/></Types>"#,
                    1,
                )
                .into_bytes(),
            "ppt/_rels/presentation.xml.rels" => text(data)
                .replacen(
                    "</Relationships>",
                    r#"<Relationship Id="rIdPresProps" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/presProps" Target="presProps.xml"/></Relationships>"#,
                    1,
                )
                .into_bytes(),
            _ => data,
        }
    });
    assert!(!found, "the package has presentation properties already");
    let mut zip = ZipWriter::new_append(Cursor::new(package)).expect("an appendable package");
    zip.start_file(
        "ppt/presProps.xml",
        SimpleFileOptions::default().compression_method(CompressionMethod::Stored),
    )
    .expect("an entry");
    zip.write_all(
        format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><p:presentationPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">{children}</p:presentationPr>"#
        )
        .as_bytes(),
    )
    .expect("written");
    zip.finish().expect("a package").into_inner()
}
