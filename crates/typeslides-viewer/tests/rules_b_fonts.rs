//! Rules of the font settings and of the fonts the viewer fetches (viewer.md 「설정」 글꼴).

use crate::support;
use crate::viewer_md;

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::sleep;
use std::time::{Duration, Instant};

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use support::{Framed, framed, scratch, viewer_in};
use typecore_app::AppCore;
use typecore_app::dispatch::DispatchCore;
use typecore_app::dispatch::Page;
use typecore_app::font_report::FontReport;
use typecore_app::font_report::UnreadFont;
use typecore_app::fonts_ui::FontsUiCore;
use typecore_app::opening::OpeningCore;
use typecore_app::settings::Section;
use typecore_apphost::fetch::{Transport, TransportFailure};
use typecore_commands::CoreCommand;
use typecore_doc::UnreadReason;
use typecore_font::{AppFonts, app_font_files, app_font_groups};
use typecore_l10n::{Language, Localizer};
use typeslides_viewer::SLIDES_TEXTS;
use typeslides_viewer::Viewer;
use typeslides_viewer::resources;

const WINDOW: (f32, f32) = (1280.0, 800.0);

/// A transport over the app font set's folder that hands over one part and holds the rest until
/// it is opened.
struct Held {
    open: AtomicBool,
}

impl Transport for Held {
    fn get(
        &self,
        url: &str,
        part: &mut dyn FnMut(&[u8]) -> bool,
    ) -> Result<bool, TransportFailure> {
        let name = url.rsplit('/').next().unwrap_or_default();
        let bytes =
            std::fs::read(support::font_dir().join(name)).map_err(|_| TransportFailure::Missing)?;
        let end = Instant::now() + Duration::from_secs(60);
        for (i, chunk) in bytes.chunks(4 << 20).enumerate() {
            while i > 0 && !self.open.load(Ordering::Acquire) {
                if Instant::now() > end || !part(&[]) {
                    return Ok(false);
                }
                sleep(Duration::from_millis(10));
            }
            if !part(chunk) {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

/// The Japanese deck opened over the essential font groups, fetching through `transport`.
fn opened(dir: &Path, transport: Arc<Held>) -> Viewer {
    let store = support::shipped_store(dir);
    let deck = support::japanese_deck_in(dir, "분기 보고");
    let mut viewer = viewer_in(dir);
    viewer.set_app_fonts(Some(Arc::new(
        AppFonts::new(store.clone()).expect("the lock reads"),
    )));
    viewer.set_font_store(store);
    viewer.set_font_transport(transport);
    viewer.open_path(&deck);
    support::opened(&mut viewer);
    viewer
}

/// Steps `h` with the viewer's logic until `done` holds, for at most a minute.
fn until(h: &mut Harness<'static, Framed>, what: &str, done: impl Fn(&Viewer) -> bool) {
    let end = Instant::now() + Duration::from_secs(60);
    while !done(&h.state().viewer) {
        assert!(Instant::now() < end, "{what} did not happen");
        sleep(Duration::from_millis(10));
        let ctx = h.ctx.clone();
        h.state_mut().viewer.logic(&ctx);
        h.step();
    }
}

/// The table of the app font set has a row for each group, named by its language and family,
/// and each size is the sum of the sizes the lock states for the files of that group.
#[test]
fn the_font_table_has_a_row_for_each_group_sized_by_the_sum_of_its_files() {
    let dir = scratch("rules-b-fonts-table");
    let mut v = opened(
        &dir,
        Arc::new(Held {
            open: AtomicBool::new(false),
        }),
    );
    v.open_page(Page::Settings(Section::Fonts));
    let mut h = framed(v, Language::Korean, WINDOW);
    h.run();
    let files = app_font_files().expect("the lock reads");
    let groups = app_font_groups().expect("the lock reads");
    // A row names itself, its size and its state in one label: 「<이름>, <크기> MB, <상태>」.
    let rows: Vec<String> = h
        .root()
        .children_recursive()
        .filter_map(|n| n.accesskit_node().label())
        .filter(|l| l.contains(" MB, "))
        .collect();
    assert_eq!(rows.len(), groups.len(), "one row for each group: {rows:?}");
    for file in &files {
        assert!(
            !rows.iter().any(|r| r.contains(&file.file)),
            "{} is no row of its own",
            file.file
        );
    }
    for group in &groups {
        let bytes: u64 = files
            .iter()
            .filter(|f| f.group == group.id)
            .map(|f| f.bytes)
            .sum();
        let size = format!(", {:.1} MB, ", bytes as f64 / 1_000_000.0);
        let family = files
            .iter()
            .find(|f| f.group == group.id)
            .map(|f| f.family.clone())
            .expect("a group has files");
        let row = rows
            .iter()
            .find(|r| {
                r.contains(&size) && (group.id == "base" || r.contains(&format!("({family})")))
            })
            .unwrap_or_else(|| panic!("{} has no row of {size}: {rows:?}", group.id));
        assert!(!row.is_empty());
    }
}

/// A group being fetched goes on being fetched when the settings page is left, and the status
/// bar shows how far it is.
#[test]
fn a_fetch_goes_on_when_the_settings_page_is_left_and_the_status_bar_shows_it() {
    let dir = scratch("rules-b-fonts-continue");
    let transport = Arc::new(Held {
        open: AtomicBool::new(false),
    });
    let mut h = framed(
        opened(&dir, Arc::clone(&transport)),
        Language::Korean,
        WINDOW,
    );
    until(&mut h, "the question", |v| !v.missing_fonts().is_empty());
    h.state_mut().viewer.fetch_missing_fonts();
    until(&mut h, "the first part arriving", |v| {
        v.font_downloads()
            .progress()
            .is_some_and(|(_, received, _)| received > 0)
    });
    h.state_mut()
        .viewer
        .open_page(Page::Settings(Section::Fonts));
    h.run_steps(3);
    assert_eq!(
        h.state().viewer.page(),
        Some(Page::Settings(Section::Fonts))
    );
    h.get_by_label("돌아가기").click();
    h.run_steps(3);
    assert_eq!(h.state().viewer.page(), None, "the page is left");
    assert!(
        h.state().viewer.font_downloads().busy(),
        "the fetch goes on"
    );
    h.run_steps(2);
    assert!(
        h.query_by_label_contains("글꼴 받는 중").is_some(),
        "the status bar shows the progress"
    );
    transport.open.store(true, Ordering::Release);
    until(&mut h, "the group arriving", |v| {
        !v.font_downloads().busy() && v.missing_fonts().is_empty()
    });
    assert!(h.state().viewer.font_downloads().failure().is_none());
}

/// The fonts the presentation supplies and the app did not read are listed under the header and
/// hint viewer.md gives, each with the one of the seven reasons viewer.md words, and nothing else.
#[test]
fn the_unread_fonts_are_listed_with_the_seven_reasons_viewer_md_words() {
    let doc = viewer_md::viewer_md();
    let row = doc
        .lines()
        .find(|l| l.starts_with("| 글꼴 대체 |"))
        .expect("viewer.md's 글꼴 대체 row");
    // 「<문장>」(`<Variant>`)
    let said = |variant: &str| -> String {
        let end = row
            .find(&format!("(`{variant}`)"))
            .unwrap_or_else(|| panic!("viewer.md names no {variant}"));
        let head = &row[..end];
        let start = head.rfind('「').expect("a quote opens") + '「'.len_utf8();
        head[start..].trim_end_matches('」').to_owned()
    };
    let reasons = [
        (UnreadReason::Missing, "Missing"),
        (UnreadReason::Compressed, "Compressed"),
        (UnreadReason::Malformed, "Malformed"),
        (UnreadReason::NotAFont, "NotAFont"),
        (UnreadReason::NotEnabled, "NotEnabled"),
        (UnreadReason::Bare, "Bare"),
        (UnreadReason::TooLarge, "TooLarge"),
    ];
    let report = FontReport {
        unread: reasons
            .iter()
            .map(|(reason, name)| UnreadFont {
                name: (*name).to_owned(),
                reason: *reason,
            })
            .collect(),
        ..FontReport::default()
    };
    let l10n = Localizer::new(Language::Korean, &resources());
    let sections = report.sections(&l10n, &SLIDES_TEXTS);
    assert_eq!(sections.len(), 1, "only the unread fonts have rows");
    let section = &sections[0];
    assert!(
        row.contains(&format!("「{}」", section.title.as_str())),
        "viewer.md's header: {}",
        section.title.as_str()
    );
    assert_eq!(section.rows.len(), 7);
    for (row, (_, variant)) in section.rows.iter().zip(&reasons) {
        let detail = row.detail.as_ref().expect("each row says why");
        assert_eq!(detail.as_str(), said(variant), "{variant}");
    }
    let hint = section.hint.as_ref().expect("the hint");
    assert!(
        row.contains(&format!("「{}」", hint.as_str())),
        "viewer.md's hint: {}",
        hint.as_str()
    );
}

/// Slides laid out with a font installed on this computer are named, with the font, in a line of
/// the PDF dialog beside the export button.
#[test]
fn the_pdf_dialog_names_the_slides_laid_out_with_an_installed_font_and_still_exports() {
    let dir = scratch("rules-b-pdf-installed");
    let (deck, installed) = support::installed_in(&dir);
    let mut viewer = viewer_in(&dir);
    viewer.set_export_host(support::export::RecordingHost::new(
        "분기 보고",
        Some(Path::new("/tmp/문서")),
    ));
    viewer.set_app_fonts(Some(support::fonts_with(installed)));
    viewer.open_path(&deck);
    support::opened(&mut viewer);
    let mut h = framed(viewer, Language::Korean, WINDOW);
    let report = h.state().viewer.font_report().clone();
    assert_eq!(report.installed.len(), 1, "{report:?}");
    let used = report.installed[0].used.clone();
    let ctx = h.ctx.clone();
    assert!(h.state_mut().viewer.run(
        &ctx,
        typeslides_viewer::commands::Command::Core(CoreCommand::ExportPdf)
    ));
    h.run();
    let tail = format!(
        " 이 컴퓨터에 설치된 글꼴({used}) 기준으로 배치했습니다. 다른 컴퓨터에서 열면 배치가 다를 수 있습니다."
    );
    let node = h.get_by_label_contains(" 이 컴퓨터에 설치된 글꼴(");
    let line = node
        .accesskit_node()
        .label()
        .or_else(|| node.accesskit_node().value())
        .expect("the warning line reads as its sentence");
    assert!(
        line.starts_with("슬라이드 ") && line.ends_with(&tail),
        "{line}"
    );
    let numbers = line
        .trim_start_matches("슬라이드 ")
        .trim_end_matches(&tail)
        .trim_end_matches(['은', '는']);
    // The slides are laid out one after another: the line names those laid out when it was drawn.
    let slides = h.state().viewer.font_report().installed[0].pages.len();
    assert_eq!(numbers.split(" · ").count(), slides, "{line}");
    // The dialog still offers the export beside the line.
    h.get_by_label("내보내기");
}
