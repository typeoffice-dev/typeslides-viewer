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
