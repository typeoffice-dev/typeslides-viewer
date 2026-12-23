//! The motion deck: the canvas's test deck's master, theme and font under four slides that
//! play. Slide 1 stands still. Slide 2 comes in by a fade (500 ms) and has two click steps: the
//! ellipse `a` fades in over 1 s, then the box `b` flies in from the left over 0.5 s; the boxes
//! `fixed` and `kept` and the title never move. Slide 3 comes in by a push and moves on by
//! itself 1 s after its transition (`advTm`). Slide 4 stands still. The shape `button` of
//! slide 4 can start a trigger sequence that shows the box `hidden` ([`MotionDeck::trigger`]).
//! Show settings (`p:showPr`) are no authored component, so a deck that states them is the
//! deck exported as a PPTX file with its `ppt/presProps.xml` given them ([`MotionDeck::pptx`]).

use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use typeslides_doc::{ENTRY, export_pptx, read_folder};

use super::common::app_fonts;
use super::copy_dir;

/// The slides' keys, in deck order.
pub const SLIDES: [&str; 4] = ["still", "steps", "timed", "last"];

/// How long slide 2's fade transition, its two steps and slide 3's push take, in ms.
pub const FADE_MS: u32 = 500;
pub const STEP_1_MS: u32 = 1000;
pub const STEP_2_MS: u32 = 500;
pub const ADVANCE_MS: u32 = 1000;
/// How long each morph of [`MotionDeck::morph`] lasts.
pub const MORPH_MS: u32 = 2000;
/// How long slide 1's recording is ([`MotionDeck::recorded`]), when its stroke starts, how many
/// points the stroke has and how far apart they were drawn, in ms.
pub const RECORDED_MS: u32 = 5000;
pub const STROKE_MS: u32 = 1000;
pub const STROKE_POINTS: u32 = 6;
pub const POINT_MS: u32 = 100;

/// A slide `key` of one text box named for the morph to pair, holding `text`, entered by a
/// morph by `option` (`byWord`, `byChar`) or by nothing.
fn morph_slide(key: &str, text: &str, option: Option<&str>) -> String {
    let transition = match option {
        Some(option) => format!(
            r#" transition={{{{ spd: "slow", dur: "{MORPH_MS}", morph: {{ option: "{option}" }} }}}}"#
        ),
        None => String::new(),
    };
    format!(
        r#"import {{ Shape, Slide }} from "@typeslides/components";

export default function S() {{
  return (
    <Slide layout="title-content" key="{key}"{transition}>
      <Shape key="words" morph="words" frame={{{{ x: "2cm", y: "5cm", width: "28cm", height: "4cm" }}}} geometry="rect" txBody={{{{ p: [{{ r: [{{ rPr: {{ b: true, sz: "54pt" }}, t: "{text}" }}] }}] }}}} />
    </Slide>
  );
}}
"#
    )
}

/// What the motion deck holds beyond its four slides.
#[derive(Clone, Debug, Default)]
pub struct MotionDeck {
    /// Whether slide 4 holds the trigger sequence.
    pub trigger: bool,
    /// Whether slide 4's trigger sequence starts at a media bookmark (`evt="onMediaBookmark"`)
    /// instead of a press on `button`.
    pub bookmark: bool,
    /// Whether slide 4's trigger sequence starts when a sound stops (`evt="onStopAudio"`)
    /// instead of a press on `button`.
    pub stop_audio: bool,
    /// The event on `button` slide 4's trigger sequence starts on in place of a press
    /// (`onMouseOver`, `onMouseOut`, `onDblClick`).
    pub pointer: Option<&'static str>,
    /// Whether slide 2 is [`MANY`] shapes faded in one a click, more than the played cache
    /// keeps layers for apart (`MAX_LAYERS`) unless it keeps the settled ones.
    pub many: bool,
    /// Whether slide 2 is [`LARGE`] shapes each nearly the slide's size, faded in together.
    pub large: bool,
    /// Whether slide 1 enters by a fade ([`FADE_MS`]), which the show plays from black at its
    /// start.
    pub opening: bool,
    /// Whether slides 2 to 4 are a text morphed by word into slide 3 and by letter into
    /// slide 4 ([`MORPH_MS`] each) in place of the steps, the timed slide and the last slide.
    pub morph: bool,
    /// The slide, from 1, that cannot be drawn: [`MotionDeck::pptx`] fills a shape of it with a
    /// preset colour no table holds, which the package reads and the renderer refuses.
    pub broken: Option<usize>,
    /// Whether slide 2 holds a straight line with no height, wiped in from the left by a third
    /// click step (a connector of a flow diagram, whose box has no area).
    pub line: bool,
    /// Whether slide 1 holds a recording of [`RECORDED_MS`] with one stroke, drawn from
    /// [`STROKE_MS`] on, a point every [`POINT_MS`].
    pub recorded: bool,
}

impl MotionDeck {
    /// The deck written into `dir` as the presentation folder `name`.
    pub fn write(&self, dir: &Path, name: &str) -> PathBuf {
        let root = dir.join(name);
        let canvas = Path::new(env!("CARGO_MANIFEST_DIR")).join("../typeslides-canvas/tests/deck");
        copy_dir(&canvas, &root);
        for old in ["words", "columns", "aside"] {
            std::fs::remove_file(root.join(format!("slides/{old}.tsx"))).unwrap();
        }
        std::fs::write(root.join("deck.tsx"), self.deck()).unwrap();
        let still = match self.opening {
            true => STILL.replace(
                r#"key="still">"#,
                r#"key="still" transition={{ fade: true, spd: "fast" }}>"#,
            ),
            false => STILL.to_owned(),
        };
        let still = match self.recorded {
            true => record(&root, &still, RECORDED_MS, STROKE_MS),
            false => still,
        };
        std::fs::write(root.join("slides/still.tsx"), still).unwrap();
        let steps = match (self.many, self.large, self.line) {
            (_, true, _) => many(true),
            (true, false, _) => many(false),
            (false, false, true) => STEPS
                .replace("import { Animate,", "import { Animate, Connector, Wipe,")
                .replace(
                    "      <Animate>",
                    "      <Connector key=\"rule\" frame={{ x: \"2cm\", y: \"16cm\", width: \"20cm\", height: \"0cm\" }} geometry=\"straightConnector1\" line={{ width: \"1.5pt\", color: \"#7F7F7F\" }} />\n      <Animate>",
                )
                .replace(
                    "      </Animate>",
                    "        <Wipe target=\"rule\" from=\"left\" duration={1} />\n      </Animate>",
                ),
            (false, false, false) => STEPS.to_owned(),
        };
        std::fs::write(root.join("slides/steps.tsx"), steps).unwrap();
        std::fs::write(root.join("slides/timed.tsx"), TIMED).unwrap();
        let media_event = match (self.bookmark, self.stop_audio) {
            (true, _) => Some("onMediaBookmark"),
            (_, true) => Some("onStopAudio"),
            _ => None,
        };
        let last = match (self.trigger, media_event) {
            (_, Some(evt)) => LAST_TRIGGER.replace(
                r#"stCondLst: { cond: [{ evt: "onClick", delay: "0", tgtEl: { spTgt: { spid: "button" } } }] },
          endSync"#,
                &format!(
                    r#"stCondLst: {{ cond: [{{ evt: "{evt}", delay: "0", tgtEl: {{ spTgt: {{ spid: "button" }} }} }}] }},
          endSync"#
                ),
            ),
            (true, None) => match self.pointer {
                Some(evt) => LAST_TRIGGER.replace(
                    r#"stCondLst: { cond: [{ evt: "onClick", delay: "0", tgtEl: { spTgt: { spid: "button" } } }] },
          endSync"#,
                    &format!(
                        r#"stCondLst: {{ cond: [{{ evt: "{evt}", delay: "0", tgtEl: {{ spTgt: {{ spid: "button" }} }} }}] }},
          endSync"#
                    ),
                ),
                None => LAST_TRIGGER.to_owned(),
            },
            (false, None) => LAST.to_owned(),
        };
        std::fs::write(root.join("slides/last.tsx"), last).unwrap();
        if self.morph {
            for (name, key, text, option) in [
                ("steps", "steps", "Alpha Bravo Charlie", None),
                ("timed", "timed", "Charlie Alpha", Some("byWord")),
                ("last", "last", "Alpha Charlie", Some("byChar")),
            ] {
                std::fs::write(
                    root.join(format!("slides/{name}.tsx")),
                    morph_slide(key, text, option),
                )
                .unwrap();
            }
        }
        std::fs::canonicalize(&root).unwrap()
    }

    fn deck(&self) -> String {
        r#"import { Presentation } from "@typeslides/components";
import { CorporateMaster } from "./masters/corporate";
import Still from "./slides/still";
import Steps from "./slides/steps";
import Timed from "./slides/timed";
import Last from "./slides/last";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <CorporateMaster />
    <Still />
    <Steps />
    <Timed />
    <Last />
  </Presentation>
);
"#
        .to_owned()
    }

    /// The deck exported as the PPTX file `name` in `dir`, its presentation properties stating
    /// the show settings `show` (a `p:showPr` element).
    pub fn pptx(&self, dir: &Path, name: &str, show: &str) -> PathBuf {
        let root = self.write(dir, &format!("{name}-folder"));
        let files = read_folder(&root).unwrap();
        let bytes = export_pptx(&files, ENTRY, Some(&app_fonts())).unwrap();
        let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut out = ZipWriter::new(Cursor::new(Vec::new()));
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        let mut stated = false;
        let mut entries = Vec::new();
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).unwrap();
            let entry_name = entry.name().unwrap().to_string();
            let mut data = Vec::new();
            entry.read_to_end(&mut data).unwrap();
            entries.push((entry_name, data));
        }
        let text = |data: &[u8]| String::from_utf8(data.to_vec()).unwrap();
        if entries.iter().all(|(n, _)| n != PROPS) {
            // The package states no presentation properties: the part, its relationship from
            // the presentation and its content type are added.
            for (name, data) in &mut entries {
                if name == "ppt/_rels/presentation.xml.rels" {
                    *data = text(data)
                        .replace("</Relationships>", PROPS_REL)
                        .into_bytes();
                } else if name == "[Content_Types].xml" {
                    *data = text(data).replace("</Types>", PROPS_TYPE).into_bytes();
                }
            }
            entries.push((PROPS.to_owned(), EMPTY_PROPS.as_bytes().to_vec()));
        }
        for (entry_name, mut data) in entries {
            if self
                .broken
                .is_some_and(|n| entry_name == format!("ppt/slides/slide{n}.xml"))
            {
                let xml = text(&data);
                let at = xml
                    .find("<a:schemeClr")
                    .expect("the slide fills a shape with a scheme colour");
                let end = at + xml[at..].find("/>").unwrap() + "/>".len();
                data = format!("{}{UNKNOWN_COLOUR}{}", &xml[..at], &xml[end..]).into_bytes();
            }
            if entry_name == PROPS {
                data = with_show(&text(&data), show).into_bytes();
                stated = true;
            }
            out.start_file(entry_name, options).unwrap();
            out.write_all(&data).unwrap();
        }
        assert!(stated, "the package has its presentation properties");
        let path = dir.join(name);
        std::fs::write(&path, out.finish().unwrap().into_inner()).unwrap();
        std::fs::canonicalize(&path).unwrap()
    }
}

/// A preset colour no table holds.
const UNKNOWN_COLOUR: &str = r#"<a:prstClr val="noSuchColour"/>"#;

/// The presentation properties part, and what adds it to a package that has none.
const PROPS: &str = "ppt/presProps.xml";
const PROPS_REL: &str = r#"<Relationship Id="rIdShowPr" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/presProps" Target="presProps.xml"/></Relationships>"#;
const PROPS_TYPE: &str = r#"<Override PartName="/ppt/presProps.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presProps+xml"/></Types>"#;
const EMPTY_PROPS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:presentationPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"></p:presentationPr>"#;

/// `xml`, a `p:presentationPr` part, with `show` as its show settings: in place of the ones it
/// states, else after the elements the schema puts before them.
fn with_show(xml: &str, show: &str) -> String {
    if let (Some(start), Some(end)) = (xml.find("<p:showPr"), xml.find("</p:showPr>")) {
        return format!(
            "{}{show}{}",
            &xml[..start],
            &xml[end + "</p:showPr>".len()..]
        );
    }
    if let Some(start) = xml.find("<p:showPr")
        && let Some(close) = xml[start..].find("/>")
    {
        return format!("{}{show}{}", &xml[..start], &xml[start + close + 2..]);
    }
    let before = ["</p:prnPr>", "</p:webPr>", "</p:htmlPubPr>"];
    for tag in before {
        if let Some(at) = xml.find(tag) {
            let at = at + tag.len();
            return format!("{}{show}{}", &xml[..at], &xml[at..]);
        }
    }
    let open = xml.find("<p:presentationPr").unwrap();
    let at = open + xml[open..].find('>').unwrap() + 1;
    format!("{}{show}{}", &xml[..at], &xml[at..])
}

const STILL: &str = r#"import { Shape, Slide, Title } from "@typeslides/components";

export default function Still() {
  return (
    <Slide layout="title-content" key="still">
      <Title>Still</Title>
      <Shape key="box" frame={{ x: "2cm", y: "5cm", width: "6cm", height: "4cm" }} geometry="rect" fill={{ scheme: "accent1" }} />
    </Slide>
  );
}
"#;

/// The slide `source` of the deck folder `root` with a recording of `length` ms, whose files are
/// written there: its narration and one stroke of [`STROKE_POINTS`] points, drawn from `start` ms
/// on, a point every [`POINT_MS`].
pub fn record(root: &Path, source: &str, length: u32, start: u32) -> String {
    let media = root.join("media/narration");
    std::fs::create_dir_all(&media).unwrap();
    std::fs::write(media.join("recorded.wav"), SILENT_WAVE).unwrap();
    std::fs::write(media.join("icon.png"), PIXEL).unwrap();
    std::fs::write(media.join("recorded-ink.xml"), stroke(start)).unwrap();
    let narration = format!(
        r#"      <Narration src="media/narration/recorded.wav" recorded={{{}}} ink={{{{ src: "media/narration/recorded-ink.xml", frame: {{ x: "12cm", y: "5cm", width: "10cm", height: "4cm" }} }}}} />
"#,
        f64::from(length) / 1000.0
    );
    source
        .replacen("import { ", "import { Narration, ", 1)
        .replace("    </Slide>", &format!("{narration}    </Slide>"))
}

/// A WAVE file of no samples.
const SILENT_WAVE: &[u8] = b"RIFF\x24\x00\x00\x00WAVEfmt \x10\x00\x00\x00\x01\x00\x01\x00\x80\xbb\x00\x00\x00\x77\x01\x00\x02\x00\x10\x00data\x00\x00\x00\x00";

/// A picture of one clear pixel: the narration's icon.
const PIXEL: &[u8] = b"\x89\x50\x4e\x47\x0d\x0a\x1a\x0a\x00\x00\x00\x0d\x49\x48\x44\x52\x00\x00\x00\x01\x00\x00\x00\x01\x08\x06\x00\x00\x00\x1f\x15\xc4\x89\x00\x00\x00\x0b\x49\x44\x41\x54\x78\x9c\x63\x60\x00\x02\x00\x00\x05\x00\x01\x7a\x5e\xab\x3f\x00\x00\x00\x00\x49\x45\x4e\x44\xae\x42\x60\x82";

/// The ink action file of a recording: one stroke started at `start` ms.
fn stroke(start: u32) -> String {
    let points: Vec<String> = (0..STROKE_POINTS)
        .map(|i| format!("{} {} {}", 1000 * i, 1000 * (i % 2), POINT_MS * i))
        .collect();
    format!(
        r##"<iact:actions xmlns:iact="http://schemas.microsoft.com/office/powerpoint/2014/inkAction" lengthUnit="cm" timeUnit="ms"><inkml:definitions xmlns:inkml="http://www.w3.org/2003/InkML"><inkml:context xml:id="ctx0"><inkml:inkSource xml:id="inkSrc0"><inkml:traceFormat><inkml:channel name="X" type="integer" units="cm"/><inkml:channel name="Y" type="integer" units="cm"/><inkml:channel name="T" type="integer" units="dev"/></inkml:traceFormat><inkml:channelProperties><inkml:channelProperty channel="X" name="resolution" value="1000" units="1/cm"/><inkml:channelProperty channel="Y" name="resolution" value="1000" units="1/cm"/><inkml:channelProperty channel="T" name="resolution" value="1" units="1/dev"/></inkml:channelProperties></inkml:inkSource></inkml:context><inkml:brush xml:id="br0"><inkml:brushProperty name="width" value="0.1" units="cm"/><inkml:brushProperty name="height" value="0.1" units="cm"/><inkml:brushProperty name="color" value="#FF0000"/></inkml:brush></inkml:definitions><iact:action type="add" startTime="{start}"><iact:actionData><inkml:trace xmlns:inkml="http://www.w3.org/2003/InkML" contextRef="#ctx0" brushRef="#br0">{}</inkml:trace></iact:actionData></iact:action></iact:actions>"##,
        points.join(", ")
    )
}

/// The slide whose source an edit changes: `steps.tsx`.
pub const STEPS: &str = r#"import { Animate, Fade, FlyIn, Shape, Slide, Title } from "@typeslides/components";

export default function Steps() {
  return (
    <Slide layout="title-content" key="steps" transition={{ fade: true, spd: "fast" }}>
      <Title>Steps</Title>
      <Shape key="fixed" frame={{ x: "2cm", y: "5cm", width: "6cm", height: "4cm" }} geometry="rect" fill={{ scheme: "accent1" }} />
      <Shape key="a" frame={{ x: "10cm", y: "5cm", width: "6cm", height: "4cm" }} geometry="ellipse" fill={{ scheme: "accent2" }} />
      <Shape key="kept" frame={{ x: "26cm", y: "5cm", width: "6cm", height: "4cm" }} geometry="rect" fill={{ scheme: "accent3" }} />
      <Shape key="b" frame={{ x: "18cm", y: "11cm", width: "6cm", height: "4cm" }} geometry="rect" fill={{ scheme: "accent6" }} />
      <Animate>
        <Fade target="a" duration={1} />
        <FlyIn target="b" from="left" duration={0.5} />
      </Animate>
    </Slide>
  );
}
"#;

/// How many shapes the slide [`many`] fades in, one a click: far more than the played cache
/// keeps layers for apart.
pub const MANY: usize = 300;

/// How many shapes the size of the slide [`many`] fades in together when they are large: more
/// than the played cache's byte budget holds as layers of their own on a 1280 by 800 point
/// screen at 2 pixels a point.
pub const LARGE: usize = 20;

/// Slide 2 as [`MANY`] small shapes in a grid, each faded in on a click of its own, or
/// [`LARGE`] shapes each nearly the slide's size (`large`), faded in together on one click.
fn many(large: bool) -> String {
    let mut shapes = String::new();
    let mut fades = String::new();
    let count = if large { LARGE } else { MANY };
    for i in 0..count {
        let (x, y, w, h) = match large {
            true => (0.5 + 0.02 * i as f64, 0.5, 32.0, 18.0),
            false => (1.0 + 1.6 * (i % 20) as f64, 3.5 + (i / 20) as f64, 1.4, 0.8),
        };
        shapes.push_str(&format!(
            "      <Shape key=\"s{i}\" frame={{{{ x: \"{x}cm\", y: \"{y}cm\", width: \"{w}cm\", height: \"{h}cm\" }}}} geometry=\"rect\" fill={{{{ scheme: \"accent{}\" }}}} />\n",
            1 + i % 6
        ));
        let start = match (large, i) {
            (true, 1..) => " start=\"withPrevious\"",
            _ => "",
        };
        fades.push_str(&format!(
            "        <Fade target=\"s{i}\" duration={{0.5}}{start} />\n"
        ));
    }
    format!(
        r#"import {{ Animate, Fade, Shape, Slide, Title }} from "@typeslides/components";

export default function Steps() {{
  return (
    <Slide layout="title-content" key="steps" transition={{{{ fade: true, spd: "fast" }}}}>
      <Title>Steps</Title>
{shapes}      <Animate>
{fades}      </Animate>
    </Slide>
  );
}}
"#
    )
}

const TIMED: &str = r#"import { Shape, Slide, Title } from "@typeslides/components";

export default function Timed() {
  return (
    <Slide layout="title-content" key="timed" transition={{ push: true, spd: "fast", advTm: "1000" }}>
      <Title>Timed</Title>
      <Shape key="box" frame={{ x: "2cm", y: "5cm", width: "6cm", height: "4cm" }} geometry="rect" fill={{ scheme: "accent4" }} />
    </Slide>
  );
}
"#;

const LAST: &str = r#"import { Shape, Slide, Title } from "@typeslides/components";

export default function Last() {
  return (
    <Slide layout="title-content" key="last">
      <Title>Last</Title>
      <Shape key="button" frame={{ x: "2cm", y: "5cm", width: "6cm", height: "4cm" }} geometry="rect" fill={{ scheme: "accent5" }} />
    </Slide>
  );
}
"#;

/// Slide 4 with a trigger sequence, a press on `button` showing `hidden` (an appear), beside
/// its main sequence's one click step, which shows `extra`.
const LAST_TRIGGER: &str = r#"import { Shape, Slide, Title } from "@typeslides/components";

const appear = {
  cTn: {
    id: 3, fill: "hold", stCondLst: { cond: [{ delay: "0" }] },
    childTnLst: { par: [{ cTn: {
      id: 4, fill: "hold", stCondLst: { cond: [{ delay: "0" }] },
      childTnLst: { par: [{ cTn: {
        id: 5, presetClass: "entr", presetId: 1, presetSubtype: 0, fill: "hold", grpId: 0, nodeType: "clickEffect",
        stCondLst: { cond: [{ delay: "0" }] },
        childTnLst: { set: [{ cBhvr: { cTn: { id: 6, dur: "1", fill: "hold", stCondLst: { cond: [{ delay: "0" }] } }, tgtEl: { spTgt: { spid: "hidden" } }, attrNameLst: { attrName: ["style.visibility"] } }, to: { strVal: { val: "visible" } } }] },
      } }] },
    } }] },
  },
};

export default function Last() {
  return (
    <Slide layout="title-content" key="last" timing={{
      tnLst: { par: [{ cTn: { id: 1, dur: "indefinite", restart: "never", nodeType: "tmRoot", childTnLst: { seq: [{
        concurrent: true, nextAc: "seek",
        cTn: {
          id: 7, dur: "indefinite", nodeType: "mainSeq",
          childTnLst: { par: [{ cTn: {
            id: 8, fill: "hold", stCondLst: { cond: [{ delay: "indefinite" }] },
            childTnLst: { par: [{ cTn: {
              id: 9, fill: "hold", stCondLst: { cond: [{ delay: "0" }] },
              childTnLst: { par: [{ cTn: {
                id: 10, presetClass: "entr", presetId: 1, presetSubtype: 0, fill: "hold", grpId: 0, nodeType: "clickEffect",
                stCondLst: { cond: [{ delay: "0" }] },
                childTnLst: { set: [{ cBhvr: { cTn: { id: 11, dur: "1", fill: "hold", stCondLst: { cond: [{ delay: "0" }] } }, tgtEl: { spTgt: { spid: "extra" } }, attrNameLst: { attrName: ["style.visibility"] } }, to: { strVal: { val: "visible" } } }] },
              } }] },
            } }] },
          } }] },
        },
        prevCondLst: { cond: [{ evt: "onPrev", delay: "0", tgtEl: { sldTgt: true } }] },
        nextCondLst: { cond: [{ evt: "onNext", delay: "0", tgtEl: { sldTgt: true } }] },
      }, {
        concurrent: true, nextAc: "seek",
        cTn: {
          id: 2, restart: "whenNotActive", fill: "hold", evtFilter: "cancelBubble", nodeType: "interactiveSeq",
          stCondLst: { cond: [{ evt: "onClick", delay: "0", tgtEl: { spTgt: { spid: "button" } } }] },
          endSync: { evt: "end", delay: "0", rtn: { val: "all" } },
          childTnLst: { par: [appear] },
        },
        nextCondLst: { cond: [{ evt: "onClick", delay: "0", tgtEl: { spTgt: { spid: "button" } } }] },
      }] } } }] },
      bldLst: { bldP: [{ spid: "hidden", grpId: 0, animBg: true }, { spid: "extra", grpId: 0, animBg: true }] },
    }}>
      <Title>Last</Title>
      <Shape key="button" name="Start button" frame={{ x: "2cm", y: "5cm", width: "6cm", height: "4cm" }} geometry="rect" fill={{ scheme: "accent5" }} />
      <Shape key="hidden" frame={{ x: "12cm", y: "5cm", width: "6cm", height: "4cm" }} geometry="rect" fill={{ scheme: "accent2" }} />
      <Shape key="extra" frame={{ x: "22cm", y: "5cm", width: "6cm", height: "4cm" }} geometry="rect" fill={{ scheme: "accent6" }} />
    </Slide>
  );
}
"#;
