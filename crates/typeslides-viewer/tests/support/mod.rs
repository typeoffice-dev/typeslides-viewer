//! What the viewer's integration tests share: scratch folders, the canvas's test deck as a
//! folder and as a PPTX file, a viewer whose app data is in a scratch folder, the parts of the
//! status bar's right group as a frame draws them ([`status_right`]), what the PDF export's
//! tests share ([`export`]), faces a test installs ([`faces`]) and a finger on a harness
//! ([`touch`]).
#![allow(dead_code)]

use jiff::tz::TimeZone;
use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command as Process;
use std::sync::{Arc, Mutex};
use std::thread::{ThreadId, current, sleep};
use std::time::{Duration, Instant};
use typecore_app::AppCore;
use typecore_app::dispatch::DispatchCore;
use typecore_panels::keys::PANELS_ZOOM_SLIDER;
use typeslides_viewer::VIEWER;

pub mod board;
pub(crate) use crate::common;
pub mod draw;
mod drawn;
pub mod export;
pub mod faces;
pub mod link_deck;
pub mod live;
pub mod media;
pub mod motion;
pub mod pointer;
pub mod show;
#[path = "../../../typeslides-session/tests/common/signed.rs"]
pub mod signed;
pub mod touch;

use egui::{Rect, Role, Theme, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::Value;
use typecore_app::font_store::FontStore;
use typecore_apphost::app_data::AppData;
use typecore_font::{AppFonts, DirectorySource, InstalledFonts};
use typecore_l10n::{Language, Localizer};
use typecore_look::widgets::STATUS_BAR_HEIGHT;
use typeslides_doc::{ENTRY, EmbedFonts};
use typeslides_viewer::commands::{Command, STATUS_BAR, Slot};
use typeslides_viewer::commands::{ViewerCommand, ViewerCommands};
use typeslides_viewer::keys::{
    VIEWER_COMMAND_ZOOM_FIT, VIEWER_COMMAND_ZOOM_IN, VIEWER_COMMAND_ZOOM_OUT,
};
use typeslides_viewer::{Viewer, resources};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

/// Waits until the presentation `viewer` was asked to open has opened or been refused: a
/// presentation opened from a path opens on a thread of its own, and the window takes the
/// answer in a later frame.
pub fn opened(viewer: &mut Viewer) {
    let ctx = egui::Context::default();
    let end = Instant::now() + Duration::from_secs(120);
    while viewer.opening_pending() {
        assert!(Instant::now() < end, "the presentation never opened");
        sleep(Duration::from_millis(5));
        viewer.logic(&ctx);
    }
}

/// Holds a dialog to its layout: its `body` stands under its `title` and over each of its
/// `buttons`, in an area of a height of its own.
pub fn assert_dialog_layout(title: Rect, body: Rect, buttons: &[Rect]) {
    assert!(body.height() > 0.0, "the body has a height: {body:?}");
    assert!(
        title.bottom() <= body.top(),
        "the body stands under the title: {title:?} then {body:?}"
    );
    for button in buttons {
        assert!(
            body.bottom() <= button.top(),
            "the body stands over a button: {body:?} then {button:?}"
        );
    }
}

/// [`assert_dialog_layout`] for the dialog open in `h`, its parts found by their labels.
pub fn assert_dialog_body<S>(h: &Harness<'_, S>, title: &str, body: &str, buttons: &[&str]) {
    let buttons: Vec<Rect> = buttons.iter().map(|b| h.get_by_label(b).rect()).collect();
    assert_dialog_layout(
        h.get_by_role_and_label(Role::Label, title).rect(),
        h.get_by_label(body).rect(),
        &buttons,
    );
}

/// Steps `h` until the canvas's drawing threads drew every picture its frames ask for, then
/// runs it to rest: the screen as a person sees it once its slides are drawn.
pub fn settle<S>(h: &mut Harness<'_, S>, viewer: fn(&S) -> &Viewer) {
    drawn::settle(h, viewer);
}

/// Starts 「잉크 재생」 and steps `h` until the slide is drawn without its ink, which the replay
/// waits for: the next frame is its first. That takes longer here than the longest replay. A
/// replay asks frame after frame, so it is stepped, not run to rest.
pub fn start_replay(h: &mut Harness<'static, Framed>) {
    let ctx = h.ctx.clone();
    let replay = Command::Product(ViewerCommand::InkReplay);
    assert!(h.state_mut().viewer.run(&ctx, replay), "{replay:?}");
    h.step();
    h.input_mut().time = Some(ctx.input(|i| i.time) + 60.0);
    let end = Instant::now() + Duration::from_secs(60);
    while h.state().viewer.canvas().cache().ahead_count() != (0, 0) {
        assert!(Instant::now() < end, "the drawing threads never landed");
        sleep(Duration::from_millis(5));
        h.step();
        h.input_mut().time = None;
    }
}

/// The scratch folders handed out in this run of the test binary, each with the test (its
/// thread) that holds it.
static TAKEN: Mutex<BTreeMap<String, ThreadId>> = Mutex::new(BTreeMap::new());

/// A folder of its own for the test `name`, emptied first. The tests of a binary run side by
/// side, each on its own thread, so a name belongs to the test that asked for it first: another
/// test asking for it would empty the folder under the first. The same test may ask again.
pub fn scratch(name: &str) -> PathBuf {
    let me = current().id();
    let holder = *TAKEN
        .lock()
        .expect("no test panicked holding the names")
        .entry(name.to_owned())
        .or_insert(me);
    assert_eq!(
        holder, me,
        "the scratch folder {name} is another test's already"
    );
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The folder `from` copied to `to` with everything in it.
pub fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).unwrap();
        }
    }
}

/// The canvas's test deck copied into `dir` as the presentation folder `name`.
pub fn deck_in(dir: &Path, name: &str) -> PathBuf {
    let deck = dir.join(name);
    copy_dir(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../typeslides-canvas/tests/deck"),
        &deck,
    );
    std::fs::canonicalize(&deck).unwrap()
}

/// The presentation the mockup's frames show, as a folder `name` in `dir`: five slides in the
/// section 「실적」, the fourth hidden, the third with its notes and a comment, on the canvas's
/// test deck's master (viewer.md 「치수」, the frames' 슬라이드 3/5).
pub fn frame_deck(dir: &Path, name: &str) -> PathBuf {
    let deck = deck_in(dir, name);
    let slides = deck.join("slides");
    std::fs::remove_dir_all(&slides).unwrap();
    std::fs::create_dir_all(&slides).unwrap();
    let notes = [
        "인사와 함께 오늘 다룰 세 가지(실적, 지역별 매출, 다음 분기 계획)를 먼저 말한다.",
        "요약은 숫자만 짚고 넘어간다. 자세한 내용은 다음 슬라이드에서 설명한다.",
        "매출은 신규 계약 34건이 이끌었다고 설명한다. 4분기 막대는 예상치이므로 회색으로 표시했다는 점을 말한다.",
        "",
        "갱신 계약 일정은 11월 첫 주에 확정한다. 질문을 받고 마친다.",
    ];
    let titles = [
        "2026년 3분기 실적 보고",
        "요약",
        "분기 핵심 지표",
        "지역별 매출",
        "다음 분기 계획",
    ];
    let mut imports = String::new();
    let mut order = String::new();
    for (i, (title, note)) in titles.iter().zip(notes).enumerate() {
        let n = i + 1;
        let hidden = if n == 4 { " show={false}" } else { "" };
        let notes = if note.is_empty() {
            String::new()
        } else {
            format!("      <Notes>\n        <P>{note}</P>\n      </Notes>\n")
        };
        let comment = if n == 3 {
            "      <Comment\n        key=\"check\"\n        author=\"김지원\"\n        initials=\"JW\"\n        created=\"2026-10-01T09:00:00.000\"\n        pos={{ x: \"20cm\", y: \"5cm\" }}\n      >\n        12%는 잠정치인가요?\n      </Comment>\n"
        } else {
            ""
        };
        let source = format!(
            "import {{ Comment, Notes, P, Slide, Title }} from \"@typeslides/components\";\n\nexport default function Slide{n}() {{\n  return (\n    <Slide layout=\"title-content\" key=\"slide{n}\"{hidden}>\n      <Title>{title}</Title>\n{comment}{notes}    </Slide>\n  );\n}}\n"
        );
        std::fs::write(slides.join(format!("slide{n}.tsx")), source).unwrap();
        imports.push_str(&format!("import Slide{n} from \"./slides/slide{n}\";\n"));
        order.push_str(&format!("      <Slide{n} />\n"));
    }
    let entry = format!(
        "import {{ Presentation, Section }} from \"@typeslides/components\";\nimport {{ CorporateMaster }} from \"./masters/corporate\";\n{imports}\nexport default (\n  <Presentation slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}>\n    <CorporateMaster />\n    <Section name=\"실적\">\n{order}    </Section>\n  </Presentation>\n);\n"
    );
    std::fs::write(deck.join("deck.tsx"), entry).unwrap();
    deck
}

/// The canvas's test deck copied into `dir` as the presentation folder `name`, set in Calibri,
/// with a run of Japanese in Noto Sans JP on its first slide only: only that slide needs the
/// Japanese Gothic group, which the app fetches on confirmation.
pub fn japanese_deck_in(dir: &Path, name: &str) -> PathBuf {
    let deck = deck_in(dir, name);
    std::fs::remove_dir_all(deck.join("fonts")).unwrap();
    let theme = deck.join("theme.ts");
    let text = std::fs::read_to_string(&theme).unwrap();
    std::fs::write(&theme, text.replace("Typecore Test Mtx Sample", "Calibri")).unwrap();
    let words = deck.join("slides/words.tsx");
    let text = std::fs::read_to_string(&words).unwrap();
    assert!(text.contains("<P>Costs held.</P>"));
    let text = text
        .replace(
            "import { Notes, P, Slide, TextBox, Title }",
            "import { Notes, P, R, Slide, TextBox, Title }",
        )
        .replace(
            "<P>Costs held.</P>",
            "<P><R font={{ latin: \"Noto Sans JP\", ea: \"Noto Sans JP\" }} lang=\"ja-JP\">コストは横ばい。</R></P>",
        );
    std::fs::write(&words, text).unwrap();
    deck
}

/// Holds the write lock of the presentation folder `deck` as a writer holds it, naming
/// `program`; the lock lasts while the file is open.
pub fn hold_lock(deck: &Path, program: &str) -> File {
    let dir = deck.join(".typeslides");
    std::fs::create_dir_all(&dir).unwrap();
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(dir.join("lock"))
        .unwrap();
    file.lock().unwrap();
    write!(file, "pid 1\nprogram {program}\n").unwrap();
    file
}

/// The installed fonts of `dir`: the deck's face, moved out of the deck's `fonts/`.
pub fn installed_in(dir: &Path) -> (PathBuf, Arc<InstalledFonts>) {
    let deck = deck_in(dir, "분기 보고");
    let fonts = dir.join("installed");
    std::fs::create_dir_all(&fonts).unwrap();
    std::fs::rename(
        deck.join("fonts/TypecoreTest-MtxSample.ttf"),
        fonts.join("TypecoreTest-MtxSample.ttf"),
    )
    .unwrap();
    (deck, Arc::new(InstalledFonts::in_directories(vec![fonts])))
}

/// The app font set reading `installed` between the deck's faces and its own.
pub fn fonts_with(installed: Arc<InstalledFonts>) -> Arc<AppFonts> {
    let dir = typecore_font::env::FONTS.get().map(PathBuf::from).unwrap();
    Arc::new(
        AppFonts::new(DirectorySource::new(dir))
            .unwrap()
            .with_installed(installed),
    )
}

/// The builder checkout this workspace builds against (`cargo metadata`): the folder the
/// builder's corpus and fixtures are under.
pub fn builder_checkout() -> PathBuf {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| env!("CARGO").to_string());
    let out = Process::new(cargo)
        .args(["metadata", "--format-version", "1", "--offline"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo metadata runs");
    let metadata: Value = serde_json::from_slice(&out.stdout).expect("cargo metadata is JSON");
    let manifest = metadata["packages"]
        .as_array()
        .and_then(|p| p.iter().find(|p| p["name"] == "typeslides-model"))
        .and_then(|p| p["manifest_path"].as_str())
        .expect("the workspace depends on typeslides-model");
    PathBuf::from(manifest)
        .ancestors()
        .nth(3)
        .expect("typeslides-model sits at crates/typeslides-model of the builder")
        .to_path_buf()
}

/// The app font set's folder, `$TYPECORE_FONTS`.
pub fn font_dir() -> PathBuf {
    typecore_font::env::FONTS
        .get()
        .map(PathBuf::from)
        .expect("TYPECORE_FONTS names the app font set; run TypeCORE's scripts/fetch-fonts.py")
}

/// The app font set as a packaged app reads it, in `dir`: the essential groups linked from
/// `$TYPECORE_FONTS` as the app's own folder, and an empty folder for the groups fetched.
pub fn shipped_store(dir: &Path) -> FontStore {
    shipped_store_fetching(dir, &dir.join("fetched"))
}

/// [`shipped_store`] keeping the fetched groups in `fetched`.
pub fn shipped_store_fetching(dir: &Path, fetched: &Path) -> FontStore {
    let shipped = dir.join("shipped");
    std::fs::create_dir_all(&shipped).unwrap();
    let all = FontStore::desktop(None, None).expect("the lock reads");
    let fonts = font_dir();
    for group in all.groups().iter().filter(|g| g.essential) {
        for file in &group.files {
            std::os::unix::fs::symlink(fonts.join(file), shipped.join(file)).unwrap();
        }
    }
    FontStore::desktop(Some(shipped), Some(fetched.to_path_buf())).expect("the lock reads")
}

/// A copy of the canvas's test deck in `dir` with a modern comment and its reply on the first
/// slide and a legacy comment on the second.
pub fn commented_deck(dir: &Path) -> PathBuf {
    let root = deck_in(dir, "commented");
    let words = root.join("slides/words.tsx");
    let source = std::fs::read_to_string(&words).unwrap();
    let source = source
        .replace(
            "import { Notes, P, Slide, TextBox, Title } from \"@typeslides/components\";",
            "import { Comment, Notes, P, Slide, TextBox, Title } from \"@typeslides/components\";",
        )
        .replace(
            "      <Notes>",
            "      <Comment key=\"check\" author=\"김지원\" initials=\"JW\" created=\"2026-10-01T09:00:00.000\" pos={{ x: \"20cm\", y: \"5cm\" }} replies={[{ author: \"이도윤\", created: \"2026-10-01T10:30:00.000\", text: \"확인 완료\" }]}>\n        Is this final?\n      </Comment>\n      <Notes>",
        );
    std::fs::write(&words, source).unwrap();
    // A legacy comment is preserved content, kept in a module of its own that the imported
    // profile checks.
    std::fs::write(
        root.join("slides/columns-comment.tsx"),
        "// typecore: imported\nimport { LegacyComment } from \"@typeslides/components/preserved\";\n\nexport function ColumnsComment() {\n  return (\n    <LegacyComment author=\"박서연\" created=\"2026-09-30T15:00:00.000\" pos={{ x: 10, y: 10 }}>\n      Swap the columns.\n    </LegacyComment>\n  );\n}\n",
    )
    .unwrap();
    let columns = root.join("slides/columns.tsx");
    let source = std::fs::read_to_string(&columns).unwrap();
    let source = source
        .replace(
            "import { Shape, Slide } from \"@typeslides/components\";",
            "import { Shape, Slide } from \"@typeslides/components\";\nimport { ColumnsComment } from \"./columns-comment\";",
        )
        .replace("    </Slide>", "      <ColumnsComment />\n    </Slide>");
    std::fs::write(&columns, source).unwrap();
    root
}

/// The canvas's test deck exported as the PPTX file `name` in `dir`.
pub fn pptx_in(dir: &Path, name: &str) -> PathBuf {
    let files = typeslides_doc::read_folder(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../typeslides-canvas/tests/deck"),
    )
    .unwrap();
    let bytes = typeslides_doc::export_pptx(&files, ENTRY, Some(&common::app_fonts())).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    std::fs::canonicalize(&path).unwrap()
}

/// [`frame_deck`] exported as the PPTX file `name` in `dir`.
pub fn frame_pptx_in(dir: &Path, name: &str) -> PathBuf {
    let folder = frame_deck(dir, &format!("{name}.folder"));
    let files = typeslides_doc::read_folder(&folder).unwrap();
    let bytes = typeslides_doc::export_pptx(&files, ENTRY, Some(&common::app_fonts())).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    std::fs::canonicalize(&path).unwrap()
}

/// The canvas's test deck exported as the PPTX file `name` in `dir` and signed
/// ([`signed::signed`]).
pub fn signed_pptx_in(dir: &Path, name: &str) -> PathBuf {
    let path = pptx_in(dir, name);
    let zip = std::fs::read(&path).unwrap();
    std::fs::write(&path, signed::signed(&zip)).unwrap();
    path
}

/// The canvas's test deck exported as the PPTX file `name` in `dir` with its central directory
/// lost, so only the local headers of its entries are left to read.
pub fn damaged_pptx_in(dir: &Path, name: &str) -> PathBuf {
    let path = pptx_in(dir, name);
    damage(&path);
    path
}

/// The PPTX file `path` with its central directory lost, so only the local headers of its
/// entries are left to read.
pub fn damage(path: &Path) {
    let zip = std::fs::read(path).unwrap();
    let end = zip
        .windows(4)
        .rposition(|w| w == [b'P', b'K', 5, 6])
        .expect("the end of central directory record");
    let directory = u32::from_le_bytes(zip[end + 16..end + 20].try_into().unwrap()) as usize;
    std::fs::write(path, &zip[..directory]).unwrap();
}

/// A compound file that holds the `PP40` stream of a PowerPoint 4.0 presentation and no
/// `PowerPoint Document`: the format before PowerPoint 97, which is not read.
pub fn old_format_presentation() -> Vec<u8> {
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    file.create_stream("/PP40")
        .unwrap()
        .write_all(&[0; 600])
        .unwrap();
    file.flush().unwrap();
    file.into_inner().into_inner()
}

/// The binary presentation `name` of `tests/fixtures/binary` copied into `dir`.
pub fn ppt_in(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/binary")
            .join(name),
        &path,
    )
    .unwrap();
    std::fs::canonicalize(&path).unwrap()
}

/// `zip` encrypted with `password` as PowerPoint encrypts a package, its salts and keys filled
/// from a fixed sequence, so every run makes the same package.
pub fn encrypted(zip: &[u8], password: &str) -> Vec<u8> {
    let mut next = 1u8;
    let mut random = |bytes: &mut [u8]| {
        for b in bytes {
            next = next.wrapping_mul(31).wrapping_add(7);
            *b = next;
        }
    };
    typeslides_pptx::encrypt(zip, password, &mut random).unwrap()
}

/// `encrypted` with one character of its keyed hash changed: the right password opens it only
/// when its integrity check is waived.
pub fn unverified(encrypted: &[u8]) -> Vec<u8> {
    let mut bytes = encrypted.to_vec();
    let attribute = b"encryptedHmacValue=\"";
    let at = bytes
        .windows(attribute.len())
        .position(|w| w == attribute)
        .expect("the agile descriptor names its keyed hash")
        + attribute.len();
    bytes[at] = if bytes[at] == b'A' { b'B' } else { b'A' };
    bytes
}

/// The canvas's test deck exported as the PPTX file `name` in `dir`, encrypted with `password`.
pub fn encrypted_pptx_in(dir: &Path, name: &str, password: &str) -> PathBuf {
    let path = pptx_in(dir, name);
    let zip = std::fs::read(&path).unwrap();
    std::fs::write(&path, encrypted(&zip, password)).unwrap();
    path
}

/// [`encrypted_pptx_in`] whose integrity check does not match ([`unverified`]).
pub fn unverified_pptx_in(dir: &Path, name: &str, password: &str) -> PathBuf {
    let path = encrypted_pptx_in(dir, name, password);
    let bytes = std::fs::read(&path).unwrap();
    std::fs::write(&path, unverified(&bytes)).unwrap();
    path
}

/// The canvas's test deck exported as the PPTX file `name` in `dir` with its face embedded
/// (`EmbedFonts::All`) and `embedTrueTypeFonts` left out of `ppt/presentation.xml`, so the
/// embedded face is listed and not used (`UnreadReason::NotEnabled`): its text is drawn in
/// another face.
pub fn pptx_with_unused_face(dir: &Path, name: &str) -> PathBuf {
    let files = typeslides_doc::read_folder(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../typeslides-canvas/tests/deck"),
    )
    .unwrap();
    let fonts = common::app_fonts();
    let built = typeslides_doc::build(&files, ENTRY, Some(&fonts)).unwrap();
    let (exported, _) =
        typeslides_doc::write_pptx_embedding(&built, &files, Some(&fonts), EmbedFonts::All, None)
            .unwrap();
    let unstated = with_part(&exported.bytes, "ppt/presentation.xml", |xml| {
        assert!(xml.contains("<p:embeddedFontLst>"), "{xml}");
        xml.replace(r#" embedTrueTypeFonts="1""#, "")
    });
    let path = dir.join(name);
    std::fs::write(&path, unstated).unwrap();
    std::fs::canonicalize(&path).unwrap()
}

/// `package` with its part `name` as `edit` makes it, which has to be another.
pub fn with_part(package: &[u8], name: &str, edit: impl Fn(&str) -> String) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(package)).unwrap();
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    let mut edited = false;
    for i in 0..archive.len() {
        let mut part = archive.by_index(i).unwrap();
        let path = part.name().unwrap().into_owned();
        let mut content = Vec::new();
        part.read_to_end(&mut content).unwrap();
        if path == name {
            let text = String::from_utf8(content).unwrap();
            let after = edit(&text);
            edited = after != text;
            content = after.into_bytes();
        }
        out.start_file(path, SimpleFileOptions::default()).unwrap();
        out.write_all(&content).unwrap();
    }
    assert!(edited, "{name} is as it was");
    out.finish().unwrap().into_inner()
}

/// A viewer that opens with the app font set and keeps its recent list in `dir`, its 「열기」
/// answered as the desktop answers it.
pub fn viewer_in(dir: &Path) -> Viewer {
    let mut v = Viewer::default();
    v.set_app_fonts(Some(common::app_fonts()));
    v.set_app_data(app_data(dir));
    // A modern comment's time as it records it, in UTC, whatever the zone of the machine.
    v.set_time_zone(TimeZone::UTC);
    v.answer_open();
    v
}

/// `viewer` in a window of `size` drawn in `language`, its look applied with the app font set as
/// the apps apply it, and run until it settles.
pub fn framed(
    viewer: Viewer,
    language: typecore_l10n::Language,
    size: (f32, f32),
) -> egui_kittest::Harness<'static, Framed> {
    framed_stepping(viewer, language, size, 0.25)
}

/// [`framed`] whose every step moves the clock by `step` seconds.
pub fn framed_stepping(
    viewer: Viewer,
    language: typecore_l10n::Language,
    size: (f32, f32),
    step: f32,
) -> egui_kittest::Harness<'static, Framed> {
    let mut harness = framed_unrun(viewer, language, size, step);
    // The slides the window asks for land over the frames that follow: a caller that waits for
    // them settles the harness ([`settle`]), so the run is not held to its step limit here.
    let _ = harness.run_ok();
    harness
}

/// [`framed_stepping`] before any frame ran: the window's first frame is the caller's to step.
pub fn framed_unrun(
    mut viewer: Viewer,
    language: typecore_l10n::Language,
    size: (f32, f32),
    step: f32,
) -> egui_kittest::Harness<'static, Framed> {
    viewer.set_language(language);
    egui_kittest::Harness::builder()
        .with_step_dt(step)
        // A `run` that settles after more than the default four steps (a build or a picture
        // landing between two frames on a loaded machine) is not a ui that never settles.
        .with_max_steps(32)
        .with_theme(Theme::Light)
        .with_size(egui::vec2(size.0, size.1))
        .with_pixels_per_point(1.0)
        .build_ui_state(
            |ui, s: &mut Framed| {
                if !s.ready {
                    // The frames are the macOS app's: shortcuts read ⌘F.
                    ui.ctx().set_os(egui::os::OperatingSystem::Mac);
                    let language = s.viewer.language();
                    s.viewer
                        .look_mut()
                        .set_fonts(ui.ctx(), &common::app_fonts(), language);
                    s.viewer.look().apply(ui.ctx());
                    // The caret is drawn in every frame: a frame's clock depends on how many
                    // frames waiting for the slides took, so a blinking caret would come and go.
                    ui.ctx()
                        .all_styles_mut(|style| style.visuals.text_cursor.blink = false);
                    s.ready = true;
                }
                s.viewer.show(ui);
            },
            Framed {
                viewer,
                ready: false,
            },
        )
}

/// What [`framed`] draws: the viewer and whether its look was applied.
pub struct Framed {
    pub viewer: Viewer,
    ready: bool,
}

/// The app data folder of the viewers [`viewer_in`] makes in `dir`.
pub fn app_data(dir: &Path) -> AppData {
    AppData::new(VIEWER, dir.join("app-data"))
}

/// How many slides the presentation `v` shows has.
pub fn slides(v: &Viewer) -> usize {
    v.presentation().map_or(0, |d| d.slides.len())
}

/// The space kittest leaves around what a harness draws (`egui_kittest` draws a harness's ui
/// inside a frame with this outer margin).
pub const KITTEST_MARGIN: f32 = 8.0;

/// The status bar of a window that fills the `screen` of a kittest harness: its bottom
/// [`STATUS_BAR_HEIGHT`] points inside the harness's margin.
pub fn status_bar(screen: Rect) -> Rect {
    let inside = screen.shrink(KITTEST_MARGIN);
    Rect::from_min_max(
        pos2(inside.left(), inside.bottom() - STATUS_BAR_HEIGHT),
        inside.max,
    )
}

/// The parts of the status bar's right group, named in `language` as the command table names
/// them, each with where the screen reader finds it in the status bar of the `screen` window
/// `h` draws: 「노트」 · 「메모」, the view buttons and, in the normal view (`zoom`), the zoom
/// control's 「축소」, slider, 「확대」 and 「창에 맞춤」.
pub fn status_right<S>(
    h: &Harness<'_, S>,
    language: Language,
    zoom: bool,
    screen: Rect,
) -> Vec<(String, Option<Rect>)> {
    let l10n = Localizer::new(language, &resources());
    let mut names = Vec::new();
    let mut optional = Vec::new();
    for slot in STATUS_BAR {
        match *slot {
            Slot::Command(command, label) | Slot::IconOnly(command, label) => {
                let name = l10n.text(label.unwrap_or(command.spec().label));
                // 「메모」 stands only for a presentation with comments, 「애니메이션」 only where
                // the slide shown has animations or its display is on.
                if matches!(
                    command,
                    Command::Product(ViewerCommand::Comments)
                        | Command::Product(ViewerCommand::Animations)
                ) {
                    optional.push(name.as_str().to_owned());
                }
                names.push(name);
            }
            Slot::Zoom if zoom => names.extend(
                [
                    VIEWER_COMMAND_ZOOM_OUT,
                    PANELS_ZOOM_SLIDER,
                    VIEWER_COMMAND_ZOOM_IN,
                    VIEWER_COMMAND_ZOOM_FIT,
                ]
                .map(|key| l10n.text(key)),
            ),
            Slot::Zoom
            | Slot::Separator
            | Slot::Find
            | Slot::Menu(_)
            | Slot::Position
            | Slot::FindButton => {}
        }
    }
    let bar = status_bar(screen);
    names
        .into_iter()
        .map(|name| {
            let rect = h
                .query_all_by_label(name.as_str())
                .map(|node| node.rect())
                .find(|rect| bar.contains(rect.center()));
            (name.as_str().to_owned(), rect)
        })
        .filter(|(name, rect)| rect.is_some() || !optional.contains(name))
        .collect()
}

/// The least number of pixels of `a` that differ from `b`'s when `b` is shifted by at most a
/// pixel either way: a framed viewer's area may stand a pixel off a frameless one's, as its
/// height is odd where the other's is even, and the pictures are the same when a shift of one
/// pixel matches them exactly.
pub fn differing_within_a_pixel(a: &image::RgbaImage, b: &image::RgbaImage) -> usize {
    assert_eq!(
        a.dimensions(),
        b.dimensions(),
        "the pictures are of one size"
    );
    let (width, height) = a.dimensions();
    let differing = |dx: i64, dy: i64| {
        let mut count = 0;
        for y in 1..height - 1 {
            for x in 1..width - 1 {
                let other = b.get_pixel((x as i64 + dx) as u32, (y as i64 + dy) as u32);
                count += usize::from(a.get_pixel(x, y) != other);
            }
        }
        count
    };
    (-1..=1)
        .flat_map(|dy| (-1..=1).map(move |dx| (dx, dy)))
        .map(|(dx, dy)| differing(dx, dy))
        .min()
        .unwrap_or(0)
}

/// The mockup's presentation with four animated shapes on its third slide (the frame
/// 「뷰어 · 애니메이션 표시」): the title appears on the first click and the key figures fly in
/// with it, the chart wipes in on the second and the note exits after it.
pub fn animated_frame_deck(dir: &std::path::Path) -> PathBuf {
    let root = frame_deck(dir, "분기 보고");
    let file = root.join("slides/slide3.tsx");
    let source = std::fs::read_to_string(&file).unwrap();
    let source = source
        .replace(
            "import { Comment, Notes, P, Slide, Title }",
            "import { Animate, Appear, Comment, FadeOut, FlyIn, Notes, P, Slide, TextBox, Title, Wipe }",
        )
        .replace(
            "<Title>분기 핵심 지표</Title>",
            "<Title key=\"제목\">분기 핵심 지표</Title>\n      <TextBox key=\"핵심 지표\" frame={{ x: \"2cm\", y: \"6cm\", width: \"10cm\", height: \"3cm\" }}>매출 412억</TextBox>\n      <TextBox key=\"분기 막대\" frame={{ x: \"2cm\", y: \"10cm\", width: \"12cm\", height: \"5cm\" }}>1분기 2분기 3분기</TextBox>\n      <TextBox key=\"설명\" frame={{ x: \"20cm\", y: \"10cm\", width: \"8cm\", height: \"5cm\" }}>신규 계약 34건</TextBox>\n      <Animate>\n        <Appear target=\"제목\" />\n        <FlyIn target=\"핵심 지표\" from=\"left\" start=\"withPrevious\" />\n        <Wipe target=\"분기 막대\" from=\"left\" />\n        <FadeOut target=\"설명\" start=\"afterPrevious\" />\n      </Animate>",
        );
    std::fs::write(&file, source).unwrap();
    root
}

/// The frame deck exported to a PPTX file whose first slide holds three boxes, one click playing
/// two effects of which the middle box's cannot be drawn (testing/e2e/web/skipped_element_deck.py).
pub fn skipped_element_pptx(dir: &Path) -> PathBuf {
    let root = frame_deck(dir, "분기 보고");
    let files = typeslides_doc::read_folder(&root).unwrap();
    let bytes = typeslides_doc::export_pptx(&files, ENTRY, Some(&common::app_fonts())).unwrap();
    let exported = dir.join("frame.pptx");
    std::fs::write(&exported, bytes).unwrap();
    let out = dir.join("skipped.pptx");
    let script =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/e2e/web/skipped_element_deck.py");
    let status = std::process::Command::new("python3")
        .arg("-I")
        .arg(script)
        .arg(&exported)
        .arg(&out)
        .status()
        .expect("python3 runs");
    assert!(status.success());
    out
}
