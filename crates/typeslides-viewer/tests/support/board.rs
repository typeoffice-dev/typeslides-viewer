//! The board: the mockup's viewer frames as numbers (`testing/frames/board.json`, written by
//! `testing/e2e/frames-board.mjs` from the generated mockup page). A frame's test draws the state
//! in a window of the frame's own size ([`window`]) and holds what it draws to the frame
//! ([`hold`]): every text the frame draws, outside the slides it shows, is published by the screen
//! on the same line and over the same stretch of it, within the tolerance `testing/e2e/lib/
//! layout.mjs` uses for the app captures. With `TYPESLIDES_FRAMES_OUT` set to a folder, [`hold`]
//! writes the picture the screen draws and the texts it published there, to be set beside the
//! frame (`testing/frames/README.md`).

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use egui::{Rect, Role, pos2, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, Node};
use serde_json::Value;

/// The space kittest leaves around what a harness draws (`support::KITTEST_MARGIN`).
const KITTEST_MARGIN: f32 = 8.0;

/// A text a frame draws: its words and where it stands in the frame, in points.
#[derive(Clone, Debug)]
pub struct Text {
    pub text: String,
    pub rect: Rect,
}

/// A frame of the board: the size of its screen and the texts it draws.
#[derive(Clone, Debug)]
pub struct Frame {
    pub size: (f32, f32),
    pub texts: Vec<Text>,
}

fn path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/frames/board.json")
}

/// The differences between the app and a frame that a decision has not settled yet
/// (`testing/frames/known.json`): per frame, the texts the screen lacks (`missing`) and the texts
/// it puts elsewhere (`moved`), each with the decision it waits for.
fn known(name: &str) -> (BTreeMap<String, String>, BTreeMap<String, String>) {
    static KNOWN: OnceLock<Value> = OnceLock::new();
    let json = KNOWN.get_or_init(|| {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/frames/known.json");
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("the known differences: {e}"));
        serde_json::from_str(&text).expect("the known differences are JSON")
    });
    let read = |kind: &str| -> BTreeMap<String, String> {
        json["known"][name][kind]
            .as_object()
            .map(|o| {
                o.iter()
                    .map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_owned()))
                    .collect()
            })
            .unwrap_or_default()
    };
    (read("missing"), read("moved"))
}

fn board() -> &'static BTreeMap<String, Frame> {
    static BOARD: OnceLock<BTreeMap<String, Frame>> = OnceLock::new();
    BOARD.get_or_init(|| {
        let text = std::fs::read_to_string(path()).unwrap_or_else(|e| panic!("the board: {e}"));
        let json: Value = serde_json::from_str(&text).expect("the board is JSON");
        let number = |v: &Value| v.as_f64().expect("a number") as f32;
        json["frames"]
            .as_object()
            .expect("the board lists frames")
            .iter()
            .map(|(name, frame)| {
                let size = frame["size"].as_array().expect("a size");
                let texts = frame["texts"]
                    .as_array()
                    .expect("texts")
                    .iter()
                    .map(|t| {
                        let r = t["rect"].as_array().expect("a rectangle");
                        Text {
                            text: t["text"].as_str().expect("words").to_owned(),
                            rect: Rect::from_min_size(
                                pos2(number(&r[0]), number(&r[1])),
                                vec2(number(&r[2]), number(&r[3])),
                            ),
                        }
                    })
                    .collect();
                let frame = Frame {
                    size: (number(&size[0]), number(&size[1])),
                    texts,
                };
                (name.clone(), frame)
            })
            .collect()
    })
}

/// The frame `name` of the board.
pub fn frame(name: &str) -> &'static Frame {
    board()
        .get(name)
        .unwrap_or_else(|| panic!("the board has no frame 「{name}」"))
}

/// The size of the harness that draws frame `name`: the frame's screen inside the margin kittest
/// leaves around it.
pub fn window(name: &str) -> (f32, f32) {
    let (w, h) = frame(name).size;
    (w + 2.0 * KITTEST_MARGIN, h + 2.0 * KITTEST_MARGIN)
}

/// The size of the harness that draws frame `name` as its screen: the viewer reads its width class
/// from the screen, which kittest's margin widens, so a frame at a class's edge (590 points,
/// narrow below 600) is drawn in a harness as wide as the frame ([`Options::page_as_screen`]).
pub fn screen(name: &str) -> (f32, f32) {
    let (w, h) = frame(name).size;
    (w, h + 2.0 * KITTEST_MARGIN)
}

/// How a frame is held: what part of it is compared, and the words of it that stay out.
#[derive(Default)]
pub struct Options {
    /// The harness is the frame's size ([`screen`]) rather than the frame's size inside the
    /// margin ([`window`]).
    pub page_as_screen: bool,
    /// Only the texts whose middle is inside one of these rectangles (frame points) are held; all
    /// of them when empty.
    pub regions: Vec<Rect>,
    /// The texts whose middle is inside one of these rectangles are left out.
    pub mask: Vec<Rect>,
    /// Words left out, each exactly or, when it ends in `*`, by its start: the example values of
    /// the frame (its slide position, its zoom) that the screen under test states otherwise.
    pub ignore: Vec<&'static str>,
}

impl Options {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn page_as_screen(mut self) -> Self {
        self.page_as_screen = true;
        self
    }

    pub fn region(mut self, x: f32, y: f32, w: f32, h: f32) -> Self {
        self.regions
            .push(Rect::from_min_size(pos2(x, y), vec2(w, h)));
        self
    }

    pub fn mask(mut self, x: f32, y: f32, w: f32, h: f32) -> Self {
        self.mask.push(Rect::from_min_size(pos2(x, y), vec2(w, h)));
        self
    }

    pub fn ignore(mut self, words: &[&'static str]) -> Self {
        self.ignore.extend_from_slice(words);
        self
    }
}

/// The words every frame leaves out: the position, zoom and version its example deck shows, and
/// a recent row's location and date.
fn example(words: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    if let Some(rest) = words.strip_prefix("슬라이드 ")
        && let Some((a, b)) = rest.split_once('/')
        && digits(a)
        && digits(b)
    {
        return true;
    }
    if let Some(rest) = words.strip_suffix('%')
        && digits(rest)
    {
        return true;
    }
    // The speaker notes of the frames' deck, which the canvas draws as a picture: the pane is
    // published by its name only.
    const NOTES: [&str; 4] = [
        "인사와 함께 오늘",
        "요약은 숫자만",
        "매출은 신규 계약",
        "갱신 계약 일정은",
    ];
    NOTES.iter().any(|n| words.starts_with(n))
        || matches!(words, "−+" | "−" | "+")
        || words.starts_with("~/")
        || words.starts_with("오늘")
        || words.starts_with("어제")
        || words
            .strip_prefix("버전 ")
            .is_some_and(|v| v.starts_with(|c: char| c.is_ascii_digit()))
}

fn normal(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A key cap the screen paints inside a control (「⌘F」): the control is named by its command.
fn painted_key(words: &str) -> bool {
    // The shortcut a menu row paints at its end is the command's, which the row's tooltip says.
    if matches!(
        words,
        "B" | "W" | "E" | "Esc" | "Delete" | "⌫" | "Return" | "Space"
    ) {
        return true;
    }
    let mut chars = words.chars();
    let modifiers = words
        .chars()
        .take_while(|c| matches!(c, '⌃' | '⌥' | '⇧' | '⌘'))
        .count();
    let rest = chars.by_ref().skip(modifiers).count();
    modifiers > 0 && (1..=6).contains(&rest)
}

/// A separator the frame sets as a text of its own between key names (「 · 」).
fn separator(words: &str) -> bool {
    words.chars().all(|c| c.is_whitespace() || c == '·')
}

/// What `h` publishes: the words of every node with its rectangle in frame points.
pub fn published<S>(h: &Harness<'_, S>) -> Vec<Text> {
    texts(h.root().children_recursive())
}

/// The words of each of `nodes` with its rectangle in frame points.
fn texts<'t>(nodes: impl Iterator<Item = Node<'t>>) -> Vec<Text> {
    let mut out = Vec::new();
    for node in nodes {
        let node = node.accesskit_node();
        let Some(bounds) = node.bounding_box() else {
            continue;
        };
        let rect = Rect::from_min_max(
            pos2(
                bounds.x0 as f32 - KITTEST_MARGIN,
                bounds.y0 as f32 - KITTEST_MARGIN,
            ),
            pos2(
                bounds.x1 as f32 - KITTEST_MARGIN,
                bounds.y1 as f32 - KITTEST_MARGIN,
            ),
        );
        let words = [
            node.label().map(|w| w.to_string()),
            node.value().map(|w| w.to_string()),
            node.description().map(|w| w.to_string()),
        ];
        for w in words.into_iter().flatten() {
            let text = normal(&w);
            if !text.is_empty() {
                out.push(Text { text, rect });
            }
        }
    }
    out
}

/// How far the nearest candidate stands from where the frame puts the text: twice its vertical
/// distance, or the gap between the two stretches of the line, whichever is larger.
fn off(want: &Text, got: &Text) -> f32 {
    let middle = want.rect.center().y;
    // A node that holds the text among others (a settings row publishing its description) is as
    // tall as its row: the text is in place when its middle lies inside the node.
    // A node taller than the text covers it: the text is in place when it stands within the
    // node's extent, or by how far it stands outside it.
    let dy = if got.rect.height() > want.rect.height() * 2.0 {
        (got.rect.top() - middle)
            .max(middle - got.rect.bottom())
            .max(0.0)
    } else {
        (got.rect.center().y - middle).abs()
    };
    let gap = (got.rect.left() - want.rect.right())
        .max(want.rect.left() - got.rect.right())
        .max(0.0);
    (dy * 2.0).max(gap)
}

/// The frame's texts the screen lacks, and those it puts further than `tolerance` points from
/// the frame's, with how far.
pub struct Difference {
    pub considered: usize,
    pub missing: Vec<String>,
    /// The texts put elsewhere, each with how far.
    pub moved: Vec<String>,
}

impl Difference {
    /// The moved texts without their distances.
    pub fn moved_words(&self) -> Vec<String> {
        self.moved
            .iter()
            .map(|m| m.split(" (").next().unwrap_or(m).to_owned())
            .collect()
    }
}

/// The texts of frame `name` that `options` keeps.
fn considered(name: &str, options: &Options) -> Vec<&'static Text> {
    let inside = |rect: &Rect, regions: &[Rect]| regions.iter().any(|r| r.contains(rect.center()));
    let kept = |t: &&Text| {
        (options.regions.is_empty() || inside(&t.rect, &options.regions))
            && !inside(&t.rect, &options.mask)
            && !painted_key(&t.text)
            && !separator(&t.text)
            && !example(&t.text)
            && !options.ignore.iter().any(|i| match i.strip_suffix('*') {
                Some(start) => t.text.starts_with(start),
                None => t.text == *i,
            })
    };
    frame(name).texts.iter().filter(kept).collect()
}

/// Compares `actual` with the texts of frame `name`.
pub fn compare(name: &str, actual: &[Text], options: &Options, tolerance: f32) -> Difference {
    let considered = considered(name, options);
    let mut missing = Vec::new();
    let mut moved = Vec::new();
    for want in &considered {
        let candidates: Vec<&Text> = actual
            .iter()
            .filter(|got| {
                let keys: Vec<&str> = got
                    .text
                    .split(|c: char| c == '·' || c == ',' || c.is_whitespace())
                    .filter(|k| !k.is_empty())
                    .collect();
                got.text == want.text
                    || keys.contains(&want.text.as_str())
                    || (want.text.chars().count() > 1 && got.text.contains(&want.text))
                    || (got.text.chars().count() > 1 && want.text.contains(&got.text))
            })
            .collect();
        let Some(nearest) = candidates
            .iter()
            .map(|got| off(want, got))
            .min_by(|a, b| a.total_cmp(b))
        else {
            missing.push(want.text.clone());
            continue;
        };
        if nearest > tolerance {
            moved.push(format!("{} ({:.0} pt off)", want.text, nearest));
        }
    }
    Difference {
        considered: considered.len(),
        missing,
        moved,
    }
}

/// Holds what `h` draws to frame `name`: panics naming every text the frame draws that the screen
/// lacks or puts more than 24 points away. With `TYPESLIDES_FRAMES_OUT` set to a folder it
/// writes the picture and the published texts there and appends its findings to `report.jsonl`
/// there instead of panicking, so a run over every frame lists every difference.
pub fn hold<S>(h: &mut Harness<'_, S>, name: &str, options: &Options) {
    let actual = published(h);
    let mut difference = compare(name, &actual, options, 24.0);
    let drawn = h.ctx.content_rect().size();
    let (w, hh) = if options.page_as_screen {
        screen(name)
    } else {
        window(name)
    };
    if (drawn.x - w).abs() > 0.5 || (drawn.y - hh).abs() > 0.5 {
        difference.moved.push(format!(
            "the harness is {} x {}, the frame needs {} x {}",
            drawn.x, drawn.y, w, hh
        ));
    }
    if let Some(out) = std::env::var_os("TYPESLIDES_FRAMES_OUT") {
        let out = Path::new(&out);
        dump(h, out, name, &actual);
        let line = serde_json::json!({
            "frame": name,
            "considered": difference.considered,
            "missing": difference.missing,
            "moved": difference.moved,
        });
        let mut report = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(out.join("report.jsonl"))
            .expect("the report opens");
        // One write, so lines of tests running side by side do not mix.
        report
            .write_all(format!("{line}\n").as_bytes())
            .expect("the report is written");
        return;
    }
    // What a decision has not settled is listed in `known.json` and must be exactly what is
    // found: a new difference and a known one that is gone both fail.
    let (known_missing, known_moved) = known(name);
    let moved = difference.moved_words();
    let new_missing: Vec<&String> = difference
        .missing
        .iter()
        .filter(|m| !known_missing.contains_key(*m))
        .collect();
    let new_moved: Vec<&String> = moved
        .iter()
        .filter(|m| !known_moved.contains_key(*m))
        .collect();
    let gone_missing: Vec<&String> = known_missing
        .keys()
        .filter(|k| !difference.missing.contains(k))
        .collect();
    let gone_moved: Vec<&String> = known_moved.keys().filter(|k| !moved.contains(k)).collect();
    assert!(
        new_missing.is_empty()
            && new_moved.is_empty()
            && gone_missing.is_empty()
            && gone_moved.is_empty(),
        "「{name}」 differs from the frame: the screen lacks {new_missing:?} and puts elsewhere {:?} ({} texts held); \
         known and no longer found: {gone_missing:?} {gone_moved:?}",
        difference.moved,
        difference.considered
    );
}

/// Holds every line of the dialog `h` shows to where frame `name` has it, within a point and a
/// half: a row that is higher or lower than the frame's moves all the lines under it. A sheet
/// stands on the lower edge of the screen, which in the harness is kittest's margin under the
/// frame's, so its lines are held that much higher; what stands behind it is held where it is.
pub fn hold_dialog<S>(h: &Harness<'_, S>, name: &str) {
    let dialog = h.get_by_role(Role::Dialog);
    let at = dialog.rect();
    let sheet = at.bottom() >= h.ctx.content_rect().bottom() - 0.5;
    let up = if sheet { KITTEST_MARGIN } else { 0.0 };
    let options = Options::new().region(
        at.left() - KITTEST_MARGIN,
        at.top() - KITTEST_MARGIN - up,
        at.width(),
        at.height(),
    );
    let inside: Vec<_> = dialog
        .children_recursive()
        .map(|node| node.accesskit_node().id())
        .collect();
    let mut actual = texts(dialog.children_recursive());
    for line in &mut actual {
        line.rect = line.rect.translate(vec2(0.0, -up));
    }
    let behind = h.root().children_recursive();
    actual.extend(texts(
        behind.filter(|node| !inside.contains(&node.accesskit_node().id())),
    ));
    let found = compare(name, &actual, &options, 3.0);
    assert!(
        found.considered > 4,
        "「{name}」: {} texts",
        found.considered
    );
    assert!(
        found.missing.is_empty() && found.moved.is_empty(),
        "「{name}」: the screen lacks {:?} and puts elsewhere {:?}",
        found.missing,
        found.moved
    );
}

/// Holds the lines of frame `name` that stand in one column where the frame has them and as far
/// apart, within a point and a half, the distances by the end-to-end lane's own rule (`spacing` of
/// `testing/e2e/lib/layout.mjs`): each line against the next one below it that starts at the
/// same left edge. A line the screen publishes on a node of another height than the frame's
/// line, as a row with its padding is, has its middle elsewhere than its words and is passed
/// over.
pub fn hold_lines<S>(h: &Harness<'_, S>, name: &str, options: &Options) {
    let actual = published(h);
    let mut lines: Vec<(&Text, Rect)> = considered(name, options)
        .into_iter()
        .filter_map(|want| {
            let mut exact = actual.iter().filter(|got| got.text == want.text);
            match (exact.next(), exact.next()) {
                (Some(got), None) => Some((want, got.rect)),
                _ => None,
            }
        })
        .collect();
    lines.sort_by(|(a, _), (b, _)| a.rect.center().y.total_cmp(&b.rect.center().y));
    let fits = |(want, got): &(&Text, Rect)| (got.height() - want.rect.height()).abs() <= 4.0;
    let mut measured = 0;
    let mut elsewhere = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let below = lines[i + 1..].iter().find(|next| {
            (next.0.rect.left() - line.0.rect.left()).abs() <= 2.0
                && next.0.rect.center().y - line.0.rect.center().y > 4.0
        });
        let Some(next) = below.filter(|next| next.1 != line.1 && fits(line) && fits(next)) else {
            continue;
        };
        measured += 1;
        let (above, under) = (line.0.rect.center().y, next.0.rect.center().y);
        let (drawn_above, drawn_under) = (line.1.center().y, next.1.center().y);
        if (drawn_above - above).abs() > 1.5 {
            elsewhere.push(format!(
                "{} at {above:.1} in the frame, {drawn_above:.1} on the screen",
                line.0.text
            ));
        }
        let (framed, drawn) = (under - above, drawn_under - drawn_above);
        if (drawn - framed).abs() > 1.5 {
            elsewhere.push(format!(
                "{} → {} {framed:.1} apart in the frame, {drawn:.1} on the screen",
                line.0.text, next.0.text
            ));
        }
    }
    assert!(measured > 0, "「{name}」: no two lines to measure");
    assert!(
        elsewhere.is_empty(),
        "「{name}」: lines stand elsewhere {elsewhere:#?}"
    );
}

fn slug(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect()
}

fn dump<S>(h: &mut Harness<'_, S>, out: &Path, name: &str, actual: &[Text]) {
    std::fs::create_dir_all(out).expect("the frames folder");
    let slug = slug(name);
    if let Ok(image) = h.render() {
        image
            .save(out.join(format!("{slug}.png")))
            .expect("the picture is written");
    }
    let texts: Vec<Value> = actual
        .iter()
        .map(|t| {
            serde_json::json!({
                "text": t.text,
                "rect": [t.rect.min.x, t.rect.min.y, t.rect.width(), t.rect.height()],
            })
        })
        .collect();
    std::fs::write(
        out.join(format!("{slug}.texts.json")),
        serde_json::to_string_pretty(&texts).expect("texts are JSON"),
    )
    .expect("the texts are written");
}
