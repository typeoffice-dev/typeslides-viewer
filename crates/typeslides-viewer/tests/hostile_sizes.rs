//! A presentation states the size of its slides itself, so the app is drawn with one of any size:
//! in every view it stands, whatever the slide's width, height and shape are.

use crate::support;

use std::io::{Cursor, Read, Write};

use support::{framed, pptx_in, scratch, settle, viewer_in};
use typecore_app::opening::OpeningCore;
use typecore_l10n::Language;
use typeslides_viewer::View;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

/// `package` with its slides `cx` by `cy` EMU.
fn sized(package: &[u8], cx: i64, cy: i64) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(package)).unwrap();
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).unwrap();
        let name = file.name().unwrap().to_string();
        let mut data = Vec::new();
        file.read_to_end(&mut data).unwrap();
        if name == "ppt/presentation.xml" {
            let mut text = String::from_utf8(data).unwrap();
            let start = text.find("<p:sldSz").expect("a slide size");
            let end = start + text[start..].find("/>").unwrap() + 2;
            text.replace_range(start..end, &format!(r#"<p:sldSz cx="{cx}" cy="{cy}"/>"#));
            data = text.into_bytes();
        }
        out.start_file(name, SimpleFileOptions::default()).unwrap();
        out.write_all(&data).unwrap();
    }
    out.finish().unwrap().into_inner()
}

#[test]
fn every_view_stands_whatever_the_slides_size_is() {
    let dir = scratch("hostile-sizes");
    let package = std::fs::read(pptx_in(&dir, "deck.pptx")).unwrap();
    let most = i64::from(i32::MAX);
    for (cx, cy) in [
        (0, 0),
        (-1, -1),
        (1, 1),
        (1, most),
        (most, 1),
        (most, most),
        (i64::MAX, i64::MAX),
        (i64::MIN, 1),
        (51_206_400, 914_400),
    ] {
        let file = dir.join(format!("{cx}x{cy}.pptx"));
        std::fs::write(&file, sized(&package, cx, cy)).unwrap();
        let mut viewer = viewer_in(&dir);
        viewer.open_path(&file);
        support::opened(&mut viewer);
        let mut h = framed(viewer, Language::English, (1296.0, 816.0));
        for view in [View::Normal, View::Sorter, View::Reading, View::Show] {
            h.state_mut().viewer.set_view(view);
            settle(&mut h, |s| &s.viewer);
            h.render().unwrap_or_else(|e| panic!("{cx} by {cy}: {e}"));
        }
    }
}
