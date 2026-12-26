//! The media deck: the canvas's test deck's master, theme and font under two slides. Slide 1
//! holds the video `clip` (a poster picture playing `media/clip.mp4`, toggled by a press) and
//! the sound `tone` (`media/tone.mp3`, 1.044 s, played from its start by a press); slide 2
//! stands still. The media files are bytes that only stand for media: the host a test gives
//! the viewer records what it is asked to play ([`Recorder`]) and plays nothing.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use typeslides_viewer::media::{HostCommand, MediaHost, PlayerId, WebAddress};

use super::copy_dir;

/// The video's and the sound's frames, in cm of the 33.867 by 19.05 cm slide.
pub const CLIP: (f32, f32, f32, f32) = (8.0, 5.0, 16.0, 9.0);
pub const TONE: (f32, f32, f32, f32) = (28.0, 15.0, 2.0, 2.0);

const DECK: &str = r#"import { Presentation } from "@typeslides/components";
import { CorporateMaster } from "./masters/corporate";
import Clip from "./slides/clip";
import After from "./slides/after";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <CorporateMaster />
    <Clip />
    <After />
  </Presentation>
);
"#;

const CLIP_SLIDE: &str = r#"import { Picture, Slide, Title } from "@typeslides/components";

export default function Clip() {
  return (
    <Slide layout="title-content" key="clip">
      <Title>Media</Title>
      <Picture key="clip" src="img/poster.png" geometry="rect" video="media/clip.mp4" descr="Clip"
               frame={{ x: "8cm", y: "5cm", width: "16cm", height: "9cm" }} />
      <Picture key="tone" src="img/poster.png" geometry="rect" audio={{ src: "media/tone.mp3", duration: 1.044 }} descr="Tone"
               frame={{ x: "28cm", y: "15cm", width: "2cm", height: "2cm" }} />
    </Slide>
  );
}
"#;

const AFTER_SLIDE: &str = r#"import { Slide, Title } from "@typeslides/components";

export default function After() {
  return (
    <Slide layout="title-content" key="after">
      <Title>After</Title>
    </Slide>
  );
}
"#;

/// The deck written into `dir` as the presentation folder `name`.
pub fn write(dir: &Path, name: &str) -> PathBuf {
    let root = dir.join(name);
    let canvas = Path::new(env!("CARGO_MANIFEST_DIR")).join("../typeslides-canvas/tests/deck");
    copy_dir(&canvas, &root);
    for old in ["words", "columns", "aside"] {
        std::fs::remove_file(root.join(format!("slides/{old}.tsx"))).unwrap();
    }
    std::fs::write(root.join("deck.tsx"), DECK).unwrap();
    std::fs::write(root.join("slides/clip.tsx"), CLIP_SLIDE).unwrap();
    std::fs::write(root.join("slides/after.tsx"), AFTER_SLIDE).unwrap();
    std::fs::create_dir_all(root.join("img")).unwrap();
    std::fs::create_dir_all(root.join("media")).unwrap();
    // The posters' picture: 16 by 9 pixels of one blue.
    image::RgbaImage::from_pixel(16, 9, image::Rgba([0x30, 0x60, 0x90, 0xff]))
        .save(root.join("img/poster.png"))
        .unwrap();
    std::fs::write(root.join("media/clip.mp4"), b"\0\0\0\x18ftypmp42clip").unwrap();
    std::fs::write(root.join("media/tone.mp3"), b"ID3\x04\0\0\0\0\0\0tone").unwrap();
    std::fs::canonicalize(&root).unwrap()
}

/// A media host that records what it is asked and reports the players a test ends.
#[derive(Clone, Default)]
pub struct Recorder {
    pub commands: Arc<Mutex<Vec<HostCommand>>>,
    pub ending: Arc<Mutex<Vec<PlayerId>>>,
    pub closing: Arc<Mutex<Vec<PlayerId>>>,
    /// Whether it plays media at web addresses itself.
    pub online: bool,
    /// Whether it says when a player plays, and the players that play since it was asked last.
    pub tells: bool,
    /// Whether its video over the show's own display hides the show's window.
    pub hides: bool,
    pub began: Arc<Mutex<Vec<PlayerId>>>,
    /// Whether the host asks the show to take the keyboard back at the next frame.
    pub focus: Arc<AtomicBool>,
    /// Whether the host is yet to close the player it was told to stop.
    pub closes: Arc<AtomicBool>,
}

impl Recorder {
    /// The commands received so far, taken.
    pub fn take(&self) -> Vec<HostCommand> {
        std::mem::take(&mut *self.commands.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Reports at the next frame that `id` plays.
    pub fn begin(&self, id: PlayerId) {
        self.began
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(id);
    }

    /// Reports `id` as ended at the next frame.
    pub fn end(&self, id: PlayerId) {
        self.ending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(id);
    }
}

impl Recorder {
    /// Reports the player `id` as closed by the person at the next frame.
    pub fn close(&self, id: PlayerId) {
        self.closing
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(id);
    }
}

impl MediaHost for Recorder {
    fn command(&self, command: HostCommand) {
        self.commands
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(command);
    }

    fn plays_online(&self, _address: &WebAddress) -> bool {
        self.online
    }

    fn ended(&self) -> Vec<PlayerId> {
        std::mem::take(&mut *self.ending.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn closed(&self) -> Vec<PlayerId> {
        std::mem::take(&mut *self.closing.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn wants_focus(&self) -> bool {
        self.focus.swap(false, Ordering::Relaxed)
    }

    fn closing(&self) -> bool {
        self.closes.load(Ordering::Relaxed) || self.focus.load(Ordering::Relaxed)
    }

    fn hides_show(&self) -> bool {
        self.hides
    }

    fn tells_begin(&self) -> bool {
        self.tells
    }

    fn began(&self) -> Vec<PlayerId> {
        std::mem::take(&mut *self.began.lock().unwrap_or_else(PoisonError::into_inner))
    }
}
