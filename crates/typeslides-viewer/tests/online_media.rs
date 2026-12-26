//! A sound or a video at an address on the web in the show (viewer.md 「보기」 미디어): the deck
//! starts it, and nothing is opened or handed to the media host until a person presses the medium
//! or the mark on it. The press follows the address as a hyperlink with that address, or plays it
//! where the host plays such an address itself.
//!
//! | Frame | Snapshot |
//! | --- | --- |
//! | 「뷰어 · 슬라이드 쇼 · 온라인 미디어」 | `media_online` |

use crate::support;

use std::path::Path;
use std::sync::Arc;

use egui::accesskit::Role;
use egui::{Event, Modifiers, OutputCommand, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use support::link_deck::rewrite;
use support::media::{CLIP, Recorder};
use support::{Framed, framed, scratch, settle, viewer_in};
use typecore_app::AppCore;
use typecore_app::opening::OpeningCore;
use typecore_l10n::{Language, Localizer};
use typecore_look::fit as pseudo;
use typeslides_doc::{ENTRY, export_pptx, read_folder};
use typeslides_panels::keys::VIEWER_MEDIA_ONLINE;
use typeslides_viewer::media::{HostCommand, MediaFile};
use typeslides_viewer::{View, resources};

/// The deck's slide, 33.867 cm wide, fills it.
const SCREEN: (f32, f32) = (1280.0, 720.0);

const ADDRESS: &str = "https://example.com/watch?v=1";

const MARK_NAME: &str = "온라인 미디어 재생";

/// The play of the video `spid` the slide starts by itself, first in the main sequence.
fn starts(spid: &str) -> String {
    format!(
        r#"<p:seq concurrent="1" nextAc="seek"><p:cTn id="902" dur="indefinite" nodeType="mainSeq"><p:childTnLst><p:par><p:cTn id="903" fill="hold"><p:stCondLst><p:cond delay="indefinite"/><p:cond evt="onBegin" delay="0"><p:tn val="902"/></p:cond></p:stCondLst><p:childTnLst><p:par><p:cTn id="904" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="905" presetID="1" presetClass="mediacall" presetSubtype="0" fill="hold" nodeType="afterEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:cmd type="call" cmd="playFrom(0.0)"><p:cBhvr><p:cTn id="906" dur="60000" fill="hold"/><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cBhvr></p:cmd></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn><p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst><p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq>"#
    )
}

/// The media deck as a package, its video at `address` and started by its slide.
fn package(dir: &Path, address: &str) -> Vec<u8> {
    let root = support::media::write(dir, "deck");
    let slide = root.join("slides/clip.tsx");
    let source = std::fs::read_to_string(&slide).unwrap();
    std::fs::write(
        &slide,
        source
            .replace("<Title>Media</Title>", "<Title>분기 소개</Title>")
            .replace("media/clip.mp4", address),
    )
    .unwrap();
    let files = read_folder(&root).unwrap();
    let exported = export_pptx(&files, ENTRY, Some(&support::common::app_fonts())).unwrap();
    let mut started = false;
    let package = rewrite(exported, |name, data| {
        if name != "ppt/slides/slide1.xml" {
            return data;
        }
        let text = String::from_utf8(data).expect("utf-8");
        let video = text.split_once("<p:video").expect("a video's node").1;
        let spid = video.split_once("<p:spTgt spid=\"").expect("its shape").1;
        let spid = spid.split_once('"').expect("an identifier").0;
        let children = "<p:childTnLst>";
        started = text.contains(children);
        text.replacen(children, &format!("{children}{}", starts(spid)), 1)
            .into_bytes()
    });
    assert!(started, "the slide has time nodes");
    package
}

/// The video's middle, where the mark stands, and a place of the video beside the mark, in shares
/// of its width and height.
const MARK: (f32, f32) = (0.5, 0.5);
const BESIDE: (f32, f32) = (0.1, 0.2);

/// The show of the deck with a video at `address` on its first slide, over a recording host that
/// plays web addresses itself when `online` is on, with every address it opened.
struct Show {
    h: Harness<'static, Framed>,
    recorder: Recorder,
    opened: Vec<String>,
}

impl Show {
    fn of(name: &str, address: &str, online: bool) -> Self {
        Self::sized(name, address, online, SCREEN)
    }

    fn sized(name: &str, address: &str, online: bool, screen: (f32, f32)) -> Self {
        let dir = scratch(name);
        let file = dir.join("online.pptx");
        std::fs::write(&file, package(&dir, address)).unwrap();
        let mut viewer = viewer_in(&dir);
        let recorder = Recorder {
            online,
            ..Recorder::default()
        };
        viewer.set_media_host(Arc::new(recorder.clone()));
        viewer.open_path(&file);
        support::opened(&mut viewer);
        viewer.go_to(0);
        viewer.set_view(View::Show);
        let mut h = framed(viewer, Language::Korean, screen);
        settle(&mut h, |s| &s.viewer);
        let mut show = Show {
            h,
            recorder,
            opened: Vec::new(),
        };
        show.steps(8);
        show
    }

    fn steps(&mut self, frames: usize) {
        for _ in 0..frames {
            self.h.step();
            let commands = &self.h.output().platform_output.commands;
            self.opened.extend(commands.iter().filter_map(|c| match c {
                OutputCommand::OpenUrl(open) => Some(open.url.clone()),
                _ => None,
            }));
        }
    }

    /// A place of the video, in shares of its width and height.
    fn on_video(&self, (across, down): (f32, f32)) -> Pos2 {
        let scale = self.h.ctx.content_rect().width() / 33.867;
        let (x, y, w, h) = CLIP;
        pos2((x + w * across) * scale, (y + h * down) * scale)
    }

    fn press(&mut self, share: (f32, f32)) {
        let at = self.on_video(share);
        self.h.event(Event::PointerMoved(at));
        self.steps(1);
        for pressed in [true, false] {
            self.h.event(Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
            self.steps(1);
        }
        self.steps(6);
    }

    /// The files handed to the host to play since the last call.
    fn started(&self) -> Vec<MediaFile> {
        self.recorder
            .take()
            .into_iter()
            .filter_map(|c| match c {
                HostCommand::Start { file, .. } => Some(file),
                _ => None,
            })
            .collect()
    }

    fn marked(&self) -> bool {
        self.h
            .query_by_role_and_label(Role::Button, MARK_NAME)
            .is_some()
    }
}

#[test]
fn a_video_the_deck_starts_opens_no_address_until_it_is_pressed() {
    let mut show = Show::of("online-media-link", ADDRESS, false);
    assert!(show.started().is_empty());
    assert!(show.opened.is_empty(), "{:?}", show.opened);
    assert!(show.marked(), "the video says it can be pressed");
    // The mark and the video beside it are pressed alike, each press one address.
    for (at, opened) in [(MARK, 1), (BESIDE, 2)] {
        show.press(at);
        assert_eq!(show.opened, vec![ADDRESS; opened]);
        assert!(show.started().is_empty());
        assert_eq!(show.h.state().viewer.showing(), Some(0));
        assert!(show.marked(), "it waits for the next press");
    }
}

#[test]
fn a_host_that_plays_web_addresses_is_handed_one_only_after_the_press() {
    let mut show = Show::of("online-media-frame", ADDRESS, true);
    assert!(show.started().is_empty());
    assert!(show.marked());
    show.press(MARK);
    let started = show.started();
    assert!(
        matches!(&started[..], [MediaFile::Web(a)] if a.as_str() == ADDRESS),
        "{started:?}"
    );
    assert!(show.opened.is_empty(), "{:?}", show.opened);
    assert!(!show.marked(), "it plays");
}

#[test]
fn a_video_at_an_address_no_link_opens_shows_no_mark_and_opens_nothing() {
    let address = "https://name:word@example.com/watch";
    let mut show = Show::of("online-media-refused", address, false);
    assert!(!show.marked());
    show.press(BESIDE);
    assert!(show.opened.is_empty(), "{:?}", show.opened);
    assert!(show.started().is_empty());
}

#[test]
fn the_mark_stands_in_the_middle_of_the_waiting_video_snapshot() {
    let frame = "뷰어 · 슬라이드 쇼 · 온라인 미디어";
    let window = support::board::window(frame);
    let mut show = Show::sized("online-media-mark", ADDRESS, false, window);
    support::board::hold(&mut show.h, frame, &support::board::Options::new());
    show.h.snapshot("media_online");
}

/// The mark is named in every language, and nothing of the show is cut around it.
#[test]
fn the_waiting_video_fits_in_every_language() {
    let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(SCREEN.0, SCREEN.1));
    pseudo::every_language(|language| {
        let mut show = Show::of(&format!("online-media-fit-{language:?}"), ADDRESS, false);
        show.h.state_mut().viewer.set_language(language);
        show.steps(2);
        let name = Localizer::new(language, &resources()).text(VIEWER_MEDIA_ONLINE);
        show.h.get_by_label(name.as_str());
        pseudo::assert_fits(show.h.output(), screen, &format!("the mark, {language:?}"));
    });
}
