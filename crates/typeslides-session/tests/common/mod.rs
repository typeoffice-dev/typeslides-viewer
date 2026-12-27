//! The test deck and a generated sequence of edits to it.

#![allow(dead_code)]

use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use typecore_doc::Built;
use typecore_doc::Files;
use typecore_font::AppFonts;
use typeslides_doc::ENTRY;
use typeslides_session::SlidesSession;

use typecore_image::corrections::encode_png;
use typecore_session::Session;
use typecore_session::SourcePatch;
use typeslides_doc::{build, read_folder};

pub fn deck_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/deck")
}

pub fn deck_files() -> Files {
    read_folder(&deck_folder()).unwrap()
}

pub fn blue_png() -> Vec<u8> {
    std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/blue.png")).unwrap()
}

/// A copy of the test deck in a folder of its own under the test's temporary directory.
pub fn deck_copy(name: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if root.exists() {
        std::fs::remove_dir_all(&root).unwrap();
    }
    for (path, bytes) in deck_files() {
        let file = root.join(&path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, bytes).unwrap();
    }
    root
}

/// Two builds are the same deck, layout and diagnostics. The test deck holds no SmartArt, so
/// no `NaN` makes a deck unequal to itself.
pub fn same(a: Option<&Built>, b: Option<&Built>) -> bool {
    a == b
}

/// Whether the state of a session without fonts is what the full path builds from its files; the
/// step and the mismatch when it is not.
pub fn compare(session: &Session) -> Result<(), String> {
    compare_with(session, None)
}

/// [`compare`] for a session that measures with `fonts`.
pub fn compare_with(session: &Session, fonts: Option<&Arc<AppFonts>>) -> Result<(), String> {
    match build(session.files(), ENTRY, fonts) {
        Ok(full) => {
            if let Some(problem) = session.problem() {
                return Err(format!(
                    "the full path builds, the fast path fails: {problem}"
                ));
            }
            if !same(session.built(), Some(&full)) {
                return Err("the fast path's build differs from the full path's".into());
            }
        }
        Err(full) => match session.problem() {
            Some(fast) if fast.to_string() == full.to_string() => {}
            Some(fast) => return Err(format!("failures differ: {fast} against {full}")),
            None => return Err(format!("the full path fails, the fast path builds: {full}")),
        },
    }
    Ok(())
}

/// One step of a generated sequence.
#[derive(Clone)]
pub enum Step {
    Patch(SourcePatch),
    File(String, Option<Vec<u8>>),
    Undo,
    Redo,
}

impl std::fmt::Debug for Step {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Step::Patch(p) => write!(f, "{}[{:?}] = {:?}", p.file, p.range, p.text),
            Step::File(path, bytes) => {
                write!(f, "{path} = {:?} bytes", bytes.as_ref().map(Vec::len))
            }
            Step::Undo => f.write_str("undo"),
            Step::Redo => f.write_str("redo"),
        }
    }
}

impl Step {
    pub fn run(&self, session: &mut Session) {
        match self {
            Step::Patch(p) => session.edit(std::slice::from_ref(p)).unwrap(),
            Step::File(path, bytes) => session.set_file(path, bytes.clone()).unwrap(),
            Step::Undo => {
                session.undo().unwrap();
            }
            Step::Redo => {
                session.redo().unwrap();
            }
        }
    }
}

/// A seeded xorshift generator: the same seed gives the same sequence on every platform.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.max(1))
    }

    pub fn below(&mut self, n: usize) -> usize {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        (x % n as u64) as usize
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

const WORDS: &[&str] = &[
    "매출",
    "Revenue",
    "売上",
    "营收",
    "營收",
    "growth 12%",
    "",
    "국내",
];

/// The byte range between `open` and the next `close`, after the first `after` in `text`.
fn between(text: &str, after: &str, open: &str, close: &str) -> Range<usize> {
    let from = text
        .find(after)
        .unwrap_or_else(|| panic!("{after:?} in {text}"));
    let start = from + text[from..].find(open).unwrap() + open.len();
    let end = start + text[start..].find(close).unwrap();
    start..end
}

fn patch(files: &Files, file: &str, range: Range<usize>, text: String) -> Step {
    assert!(std::str::from_utf8(&files[file]).is_ok());
    Step::Patch(SourcePatch {
        file: file.into(),
        range,
        text,
    })
}

/// The next step of a sequence over `files`. With `history`, undo and redo steps come too.
pub fn next_step(files: &Files, rng: &mut Rng, history: bool) -> Step {
    let text = |f: &str| std::str::from_utf8(&files[f]).unwrap().to_string();
    let kinds = if history { 9 } else { 7 };
    match rng.below(kinds) {
        0 => {
            let one = text("slides/one.tsx");
            let r = between(&one, "<Slide", "<Title>", "</Title>");
            patch(files, "slides/one.tsx", r, rng.pick(WORDS).to_string())
        }
        1 => {
            let one = text("slides/one.tsx");
            let r = between(&one, "key=\"note\"", "<P>", "</P>");
            patch(files, "slides/one.tsx", r, rng.pick(WORDS).to_string())
        }
        2 => {
            let two = text("slides/two.tsx");
            let r = between(&two, "key=\"box\"", "x: \"", "cm\"");
            let x = ["1", "2.5", "3", "7.25", "12"];
            patch(files, "slides/two.tsx", r, rng.pick(&x).to_string())
        }
        3 => {
            // A comment: the evaluated tree stays the same.
            let two = text("slides/two.tsx");
            let r = between(&two, "<Title>", "{/* ", " */}");
            patch(
                files,
                "slides/two.tsx",
                r,
                format!("note {}", rng.below(100)),
            )
        }
        4 => {
            // The master's theme: every slide inherits it.
            let theme = text("theme.ts");
            let r = between(&theme, "accent1", "rgb(\"", "\")");
            let hex = ["1F4E79", "C00000", "00B050", "7030A0"];
            patch(files, "theme.ts", r, rng.pick(&hex).to_string())
        }
        5 => {
            // A picture: not a module, read by the build itself.
            let bytes = if rng.below(2) == 0 {
                blue_png()
            } else {
                deck_files()["img/a.png"].clone()
            };
            Step::File("img/a.png".into(), Some(bytes))
        }
        6 => {
            let two = text("slides/two.tsx");
            let r = between(&two, "const items", "[\"", "\"");
            patch(files, "slides/two.tsx", r, rng.pick(WORDS).to_string())
        }
        7 => Step::Undo,
        _ => Step::Redo,
    }
}

/// A fresh session over the test deck, in memory.
pub fn session() -> Session {
    Session::from_files(deck_files(), ENTRY, None)
}

/// The test deck with `n` slides of one module each (`slides/s<i>.tsx`, keyed `s<i>`) in place
/// of its own two, under the same master.
pub fn deck_of(n: usize) -> Files {
    let mut files = deck_files();
    let mut imports = String::new();
    let mut uses = String::new();
    for i in 0..n {
        let source = format!(
            "import {{ P, Slide, TextBox, Title }} from \"@typeslides/components\";\n\n\
             export default function S{i}() {{\n  return (\n    <Slide layout=\"title-content\" key=\"s{i}\">\n      \
             <Title>Slide {i}</Title>\n      \
             <TextBox key=\"note\" frame={{{{ x: \"2cm\", y: \"5cm\", width: \"20cm\", height: \"4cm\" }}}}>\n        \
             <P>Note {i}</P>\n      </TextBox>\n    </Slide>\n  );\n}}\n"
        );
        files.insert(format!("slides/s{i}.tsx"), source.into_bytes());
        imports.push_str(&format!("import S{i} from \"./slides/s{i}\";\n"));
        uses.push_str(&format!("    <S{i} />\n"));
    }
    let deck = format!(
        "import {{ Presentation }} from \"@typeslides/components\";\n\
         import {{ CorporateMaster }} from \"./masters/corporate\";\n{imports}\n\
         export default (\n  <Presentation slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}>\n    \
         <CorporateMaster />\n{uses}  </Presentation>\n);\n"
    );
    files.insert("deck.tsx".to_owned(), deck.into_bytes());
    files
}

/// How long a computation may take before a test gives up on it.
pub const BOUND: Duration = Duration::from_secs(120);

/// The size of [`big`]: one halving reaches the provisional picture's size, so a provisional
/// picture is not the computed one.
const BIG: (u32, u32) = (3840, 2160);

/// An opaque gradient picture of [`BIG`] pixels whose blue is `blue`, as a PNG.
pub fn big(blue: u8) -> Vec<u8> {
    let (w, h) = BIG;
    let mut rgba = Vec::with_capacity(w as usize * h as usize * 4);
    for y in 0..h {
        for x in 0..w {
            rgba.extend_from_slice(&[(x * 255 / w) as u8, (y * 255 / h) as u8, blue, 255]);
        }
    }
    encode_png(w, h, &rgba).expect("the picture encodes")
}

pub const LOGO: &str = r#"<Picture key="logo" src="img/a.png" geometry="rect""#;

/// The test deck with slide one's picture `img/big.png` corrected to `brightness`, and with
/// `second`, another corrected picture `img/big2.png` beside it on slide two, when asked.
pub fn corrected_deck(brightness: &str, second: Option<&str>) -> Files {
    let mut files = deck_files();
    let one = String::from_utf8(files["slides/one.tsx"].clone()).unwrap();
    assert!(one.contains(LOGO));
    let one = one.replace(
        LOGO,
        &format!(
            r#"<Picture key="logo" src="img/big.png" corrections={{{{ brightness: "{brightness}" }}}} geometry="rect""#
        ),
    );
    files.insert("slides/one.tsx".into(), one.into_bytes());
    files.insert("img/big.png".into(), big(128));
    if let Some(b) = second {
        let two = String::from_utf8(files["slides/two.tsx"].clone()).unwrap();
        let close = two.rfind("</Slide>").expect("slide two closes");
        let picture = format!(
            r#"<Picture key="second" src="img/big2.png" corrections={{{{ brightness: "{b}" }}}} frame={{{{ x: "2cm", y: "10cm", width: "4cm", height: "3cm" }}}} />
    "#
        );
        let two = format!("{}{picture}{}", &two[..close], &two[close..]);
        files.insert("slides/two.tsx".into(), two.into_bytes());
        files.insert("img/big2.png".into(), big(32));
    }
    files
}

/// Calls `poll_bakes` until it builds or [`BOUND`] passes; whether it built.
pub fn landed(s: &mut Session) -> bool {
    let until = Instant::now() + BOUND;
    while Instant::now() < until {
        if s.poll_bakes() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    false
}
