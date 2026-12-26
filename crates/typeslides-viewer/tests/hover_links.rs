//! Links the pointer follows by coming onto them (`a:hlinkHover` of a shape, `a:hlinkMouseOver`
//! of words; viewer.md 「하이퍼링크와 동작」) in a show, the presenter view and the reading view:
//! which of them the pointer alone follows, and that slides whose links lead to each other come
//! to rest.

use crate::drawn;
use crate::support;

use std::thread::sleep;
use std::time::{Duration, Instant};

use drawn::texts;
use egui::os::OperatingSystem;
use egui::{
    Context, CursorIcon, Event, FullOutput, Key, Modifiers, OutputCommand, PointerButton, Pos2,
    RawInput, Rect, TouchDeviceId, TouchId, TouchPhase, Vec2, pos2, vec2,
};
use support::link_deck::{exported, rewrite};
use typecore_app::AppCore;
use typecore_app::refusal::RefusalCore;
use typecore_package::deferred::PackageOrigin;
use typeslides_viewer::{DESKTOP_READ_LIMITS, View, Viewer};

/// The window, which the slide of 16:9 fills.
const SCREEN: Vec2 = vec2(1280.0, 720.0);

/// The namespace the links name their relationships in.
const R: &str = r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;
const NEXT: &str = r#"r:id="" action="ppaction://hlinkshowjump?jump=nextslide""#;
const PREVIOUS: &str = r#"r:id="" action="ppaction://hlinkshowjump?jump=previousslide""#;
const LAST: &str = r#"r:id="" action="ppaction://hlinkshowjump?jump=lastslide""#;

/// A box with the element `links` in its non-visual properties and `words` (`a:p` elements) in it.
/// Every box stands 1 inch from the slide's left and top, 4 inches wide and 2 high.
fn bar(id: u32, links: &str, words: &str) -> String {
    let body = match words {
        "" => String::new(),
        words => {
            format!(r#"<p:txBody><a:bodyPr anchor="t"/><a:lstStyle/>{words}</p:txBody>"#)
        }
    };
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="bar {id}">{links}</p:cNvPr><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="914400" y="914400"/><a:ext cx="3657600" cy="1828800"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="DDDDDD"/></a:solidFill></p:spPr>{body}</p:sp>"#
    )
}

/// Inside the box of [`bar`], under its words.
const ON: Pos2 = pos2(230.0, 250.0);
/// Beside it, on the bare slide.
const OFF: Pos2 = pos2(900.0, 600.0);

/// The canvas's test deck of three slides exported to PPTX, all of them shown, `slides[i]` added
/// to the end of slide `i`'s shape tree and `rels` to the relationships of the first.
fn package(slides: [&str; 3], rels: &str, timing: &str) -> Vec<u8> {
    rewrite(exported(), |name, data| {
        let mut text = match name.ends_with(".xml") || name.ends_with(".rels") {
            true => String::from_utf8(data).expect("utf-8"),
            false => return data,
        };
        for (i, shapes) in slides.iter().enumerate() {
            if name == format!("ppt/slides/slide{}.xml", i + 1) {
                assert!(text.contains("</p:spTree>"), "a shape tree");
                text = text.replacen("</p:spTree>", &format!("{shapes}</p:spTree>"), 1);
                assert!(!text.contains("xmlns:r="), "no relationship named yet");
                text = text.replacen(r#" show="0""#, "", 1).replacen(
                    "<p:sld ",
                    &format!("<p:sld {R} "),
                    1,
                );
                if i == 0 && !timing.is_empty() {
                    text = text.replacen("</p:sld>", &format!("{timing}</p:sld>"), 1);
                }
            }
        }
        if name == "ppt/slides/_rels/slide1.xml.rels" {
            text = text.replacen("</Relationships>", &format!("{rels}</Relationships>"), 1);
        }
        text.into_bytes()
    })
}

/// A show of `package` from its first slide in `view`, the clock at 0 s.
struct Show {
    ctx: Context,
    viewer: Viewer,
    time: f64,
}

impl Show {
    fn of(package: Vec<u8>, view: View) -> Self {
        let mut viewer = Viewer::default();
        viewer.open_imported(
            PackageOrigin::Memory(package.into()),
            &DESKTOP_READ_LIMITS,
            Some(support::common::app_fonts()),
        );
        assert_eq!(viewer.message(), None);
        viewer.go_to(0);
        viewer.set_view(view);
        let mut show = Self {
            ctx: Context::default(),
            viewer,
            time: 0.0,
        };
        show.frame(Vec::new());
        show.settled();
        show
    }

    fn frame(&mut self, events: Vec<Event>) -> FullOutput {
        self.time += 1.0 / 60.0;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)),
            events,
            time: Some(self.time),
            ..RawInput::default()
        };
        let viewer = &mut self.viewer;
        let mut output = self.ctx.run_ui(input, |ui| {
            viewer.logic_at(ui.ctx(), Instant::now());
            viewer.show(ui);
        });
        output.textures_delta.clear();
        output
    }

    /// Frames until the slide shown is on the screen and the drawing threads have landed: a
    /// slide has its links from the moment its drawing is there.
    fn settled(&mut self) {
        let drawing = Instant::now() + Duration::from_secs(60);
        self.frame(Vec::new());
        while (self.viewer.show_waits() == Some(true)
            || self.viewer.canvas().cache().ahead_count().1 > 0)
            && Instant::now() < drawing
        {
            sleep(Duration::from_millis(2));
            self.frame(Vec::new());
        }
        self.frame(Vec::new());
    }

    /// The pointer moves to `at`; the slide shown once what that did is on the screen.
    fn point(&mut self, at: Pos2) -> Option<usize> {
        self.frame(vec![Event::PointerMoved(at)]);
        self.settled();
        self.viewer.showing()
    }

    /// The primary button pressed and released at `at`; the frames of the press, its release and
    /// the one after it.
    fn press(&mut self, at: Pos2) -> [FullOutput; 3] {
        self.frame(vec![Event::PointerMoved(at)]);
        let [down, up] = [true, false].map(|pressed| {
            self.frame(vec![Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }])
        });
        [down, up, self.frame(Vec::new())]
    }
}

fn hover(attributes: &str) -> String {
    format!("<a:hlinkHover {attributes}/>")
}

#[test]
fn the_pointer_coming_onto_a_linked_shape_moves_the_show() {
    for view in [View::Show, View::Reading, View::Presenter] {
        let deck = package([&bar(900, &hover(NEXT), ""), "", ""], "", "");
        let mut show = Show::of(deck, view);
        // The presenter view draws the slide shown in a part of its window.
        let (off, on) = match view {
            View::Presenter => (pos2(400.0, 400.0), pos2(120.0, 180.0)),
            _ => (OFF, ON),
        };
        assert_eq!(show.point(off), Some(0), "{view:?}: beside the shape");
        assert_eq!(show.point(on), Some(1), "{view:?}: on it");
    }
}

#[test]
fn the_pointer_follows_each_move_of_the_show_it_can_name() {
    let to_third = r#"<Relationship Id="rIdTo" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slide3.xml"/>"#;
    let jump = |to: &str| format!(r#"r:id="" action="ppaction://hlinkshowjump?jump={to}""#);
    for (link, lands) in [
        (jump("nextslide"), Some(1)),
        (jump("lastslide"), Some(2)),
        (jump("firstslide"), Some(0)),
        (jump("endshow"), None),
        (
            r#"r:id="rIdTo" action="ppaction://hlinksldjump""#.to_owned(),
            Some(2),
        ),
    ] {
        let deck = package([&bar(900, &hover(&link), ""), "", ""], to_third, "");
        let mut show = Show::of(deck, View::Show);
        show.point(OFF);
        assert_eq!(show.point(ON), lands, "{link}");
    }
}

/// Words with a link for the pointer answer over themselves, and not over the rest of their
/// shape.
#[test]
fn the_pointer_coming_onto_linked_words_moves_the_show() {
    let words = format!(
        r#"<a:p><a:r><a:rPr lang="ko-KR" sz="4000"><a:hlinkMouseOver {NEXT}/></a:rPr><a:t>다음으로</a:t></a:r></a:p>"#
    );
    let deck = || package([&bar(900, "", &words), "", ""], "", "");
    let mut show = Show::of(deck(), View::Show);
    show.point(OFF);
    assert_eq!(show.point(ON), Some(0), "the shape under the words");
    assert_eq!(show.point(pos2(130.0, 130.0)), Some(1), "the words");
}

/// Words with a link for a press follow it where they stand; the press on the rest of their shape
/// steps the show on.
#[test]
fn a_press_on_linked_words_follows_their_link() {
    let words = r#"<a:p><a:r><a:rPr lang="ko-KR" sz="4000"><a:hlinkClick r:id="" action="ppaction://hlinkshowjump?jump=lastslide"/></a:rPr><a:t>끝으로</a:t></a:r></a:p>"#;
    let mut show = Show::of(package([&bar(900, "", words), "", ""], "", ""), View::Show);
    show.press(pos2(130.0, 130.0));
    assert_eq!(show.viewer.showing(), Some(2), "the words");
    let mut show = Show::of(package([&bar(900, "", words), "", ""], "", ""), View::Show);
    show.press(ON);
    assert_eq!(show.viewer.showing(), Some(1), "the shape under them");
}

/// Two slides whose links lead to each other under the same place: the pointer that came onto the
/// first one's stays on the second, at rest and moving on inside the link, and goes back only when
/// it leaves the link and comes onto it again.
#[test]
fn slides_that_lead_to_each_other_come_to_rest_under_the_pointer() {
    let deck = package(
        [
            &bar(900, &hover(NEXT), ""),
            &bar(900, &hover(PREVIOUS), ""),
            "",
        ],
        "",
        "",
    );
    let mut show = Show::of(deck, View::Show);
    show.point(OFF);
    assert_eq!(show.point(ON), Some(1));
    for _ in 0..20 {
        // The window system may report the pointer again where it stands.
        show.frame(vec![Event::PointerMoved(ON)]);
        assert_eq!(show.viewer.showing(), Some(1), "at rest");
    }
    for step in 1..10_u8 {
        let on = ON + vec2(f32::from(step), 0.0);
        assert_eq!(show.point(on), Some(1), "moving inside the link");
    }
    assert_eq!(show.point(OFF), Some(1));
    assert_eq!(show.point(ON), Some(0), "off the link and onto it again");
}

/// What leaves the presentation is not opened by the pointer: a web address, a mail address, a
/// file, another presentation, a program and a macro. A press on the shape still asks or opens.
#[test]
fn the_pointer_alone_opens_nothing_outside_the_presentation() {
    let link = |target: &str| {
        format!(
            r#"<Relationship Id="rIdTo" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="{target}" TargetMode="External"/>"#
        )
    };
    for (attributes, rel) in [
        (r#"r:id="rIdTo""#, link("https://example.com/")),
        (r#"r:id="rIdTo""#, link("mailto:someone@example.com")),
        (
            r#"r:id="rIdTo" action="ppaction://hlinkfile""#,
            link("report.xlsx"),
        ),
        (
            r#"r:id="rIdTo" action="ppaction://hlinkpres?slideindex=1&amp;slidetitle=""#,
            link("other.pptx"),
        ),
        (
            r#"r:id="rIdTo" action="ppaction://program""#,
            link("calc.exe"),
        ),
        (
            r#"r:id="" action="ppaction://macro?name=Module1.ShowTotals""#,
            String::new(),
        ),
    ] {
        let deck = package([&bar(900, &hover(attributes), ""), "", ""], &rel, "");
        let mut show = Show::of(deck, View::Show);
        show.point(OFF);
        let still = texts(&show.frame(Vec::new()));
        let out = show.frame(vec![Event::PointerMoved(ON)]);
        assert_eq!(
            out.platform_output.cursor_icon,
            CursorIcon::PointingHand,
            "{attributes}: a press there does something"
        );
        let opened = |out: &FullOutput| {
            out.platform_output
                .commands
                .iter()
                .any(|c| matches!(c, OutputCommand::OpenUrl(_)))
        };
        assert!(!opened(&out), "{attributes}: nothing opened");
        for _ in 0..5 {
            let out = show.frame(Vec::new());
            assert!(!opened(&out), "{attributes}: nothing opened");
            assert_eq!(texts(&out), still, "{attributes}: and nothing asked");
        }
        assert_eq!(show.viewer.showing(), Some(0), "{attributes}");
        // The press is the person's own.
        let frames = show.press(ON);
        assert_eq!(show.viewer.showing(), Some(0), "{attributes}: no step");
        assert!(
            frames.iter().any(opened) || texts(&show.frame(Vec::new())) != still,
            "{attributes}: a press asks or opens"
        );
    }
}

/// A shape whose link for the pointer highlights is outlined while the pointer is over it, and not
/// before or after; one whose link does not is never.
#[test]
fn a_link_that_highlights_outlines_its_shape_under_the_pointer() {
    let link = |more: &str| hover(&format!(r#"r:id="" action="ppaction://noaction"{more}"#));
    for (more, outlined) in [(r#" highlightClick="1""#, true), ("", false)] {
        let mut show = Show::of(
            package([&bar(900, &link(more), ""), "", ""], "", ""),
            View::Show,
        );
        let mut drawn = |at| {
            show.point(at);
            show.frame(Vec::new()).shapes.len()
        };
        let (off, on, left) = (drawn(OFF), drawn(ON), drawn(OFF));
        assert_eq!(
            on > off,
            outlined,
            "{more}: {off} shapes beside it, {on} on it"
        );
        assert_eq!(left, off, "{more}: the pointer left");
    }
}

/// A finger has no pointer to come onto a shape with: a tap follows the link of the pointer once,
/// where a shape has no other, and the finger's place starts nothing after it.
#[test]
fn a_tap_follows_the_link_of_the_pointer_once() {
    let deck = package(
        [
            &bar(900, &hover(LAST), ""),
            "",
            &bar(900, &hover(PREVIOUS), ""),
        ],
        "",
        "",
    );
    let mut show = Show::of(deck, View::Show);
    let touch = |phase| Event::Touch {
        device_id: TouchDeviceId(1),
        id: TouchId(1),
        phase,
        pos: ON,
        force: None,
    };
    let button = |pressed| Event::PointerButton {
        pos: ON,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    show.frame(vec![
        touch(TouchPhase::Start),
        Event::PointerMoved(ON),
        button(true),
    ]);
    assert_eq!(show.viewer.showing(), Some(0), "the finger only went down");
    show.frame(vec![
        touch(TouchPhase::End),
        button(false),
        Event::PointerGone,
    ]);
    show.settled();
    assert_eq!(show.viewer.showing(), Some(2));
}

/// A press of the mouse where the pointer rests on a link for the pointer alone goes on to the
/// next step, as a press beside it does: only the pointer coming onto the shape follows it.
#[test]
fn a_press_on_a_link_for_the_pointer_steps_the_show_on() {
    let deck = package(
        [
            &bar(900, &hover(NEXT), ""),
            &bar(900, &hover(PREVIOUS), ""),
            "",
        ],
        "",
        "",
    );
    let mut show = Show::of(deck, View::Show);
    show.point(OFF);
    assert_eq!(show.point(ON), Some(1), "the pointer came onto it");
    show.press(ON);
    assert_eq!(show.viewer.showing(), Some(2));
}

/// On words with a link of either kind the link of their shape does not answer: a press on words for
/// the pointer goes on to the next step, and the pointer coming onto words for a press moves
/// nothing. Beside the words the shape's link answers.
#[test]
fn linked_words_stand_apart_from_their_shapes_link() {
    let words = |link: &str| {
        format!(
            r#"<a:p><a:r><a:rPr lang="ko-KR" sz="4000"><a:{link} {PREVIOUS}/></a:rPr><a:t>이전으로</a:t></a:r></a:p>"#
        )
    };
    let on_words = pos2(130.0, 130.0);
    let click = format!("<a:hlinkClick {LAST}/>");
    for (at, lands, what) in [(on_words, 1, "the words"), (ON, 2, "the shape under them")] {
        let bar = bar(900, &click, &words("hlinkMouseOver"));
        let mut show = Show::of(package([&bar, "", ""], "", ""), View::Show);
        show.press(at);
        assert_eq!(show.viewer.showing(), Some(lands), "a press on {what}");
    }
    let bar = bar(900, &hover(LAST), &words("hlinkClick"));
    let mut show = Show::of(package([&bar, "", ""], "", ""), View::Show);
    show.point(OFF);
    assert_eq!(show.point(on_words), Some(0), "the pointer on the words");
    assert_eq!(show.point(ON), Some(2), "the pointer on the shape");
}

/// A shape without a fill, a line and words, laid over a picture to make a part of it a link,
/// answers inside its outline for the pointer and for a press.
#[test]
fn a_shape_that_paints_nothing_has_its_link() {
    let fill = r#"<a:solidFill><a:srgbClr val="DDDDDD"/></a:solidFill>"#;
    let unseen = |links: &str| bar(900, links, "").replace(fill, "<a:noFill/>");
    let mut show = Show::of(package([&unseen(&hover(LAST)), "", ""], "", ""), View::Show);
    show.point(OFF);
    assert_eq!(show.point(ON), Some(2), "the pointer");
    let click = format!("<a:hlinkClick {LAST}/>");
    let mut show = Show::of(package([&unseen(&click), "", ""], "", ""), View::Show);
    show.press(ON);
    assert_eq!(show.viewer.showing(), Some(2), "a press");
}

/// Beside an outline the link answers 8 screen points from the line as it is drawn: from the middle of
/// one of 12 pt, 16 screen points wide here, 16 and no more.
#[test]
fn a_link_reaches_a_little_beside_the_line_of_its_shape() {
    let line =
        r#"<a:ln w="152400"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln></p:spPr>"#;
    let bar = bar(900, &hover(LAST), "").replace("</p:spPr>", line);
    // The box's left edge, the middle of its line, stands 96 screen points from the slide's.
    for (x, lands) in [(79.5, 0), (80.5, 2)] {
        let mut show = Show::of(package([&bar, "", ""], "", ""), View::Show);
        show.point(OFF);
        assert_eq!(show.point(pos2(x, 200.0)), Some(lands), "{x}");
    }
}

/// A shape's links answer on the shape and not in the corners of its box, for the pointer and for
/// a press.
#[test]
fn the_corner_beside_an_ellipse_is_not_its_link() {
    let click = format!("<a:hlinkClick {LAST}/>");
    let corner = pos2(100.0, 100.0);
    for (links, on) in [(hover(LAST), true), (click, false)] {
        let round = bar(900, &links, "").replace(r#"prst="rect""#, r#"prst="ellipse""#);
        let deck = || package([&round, "", ""], "", "");
        let mut show = Show::of(deck(), View::Show);
        show.point(OFF);
        assert_eq!(show.point(corner), Some(0), "{links}: the corner");
        match on {
            true => assert_eq!(show.point(ON), Some(2), "{links}: the shape"),
            false => {
                show.press(ON);
                assert_eq!(show.viewer.showing(), Some(2), "{links}: the shape");
                let mut show = Show::of(deck(), View::Show);
                show.press(corner);
                assert_eq!(show.viewer.showing(), Some(1), "{links}: beside it");
            }
        }
    }
}

/// A shape an entrance has not brought in yet has no link for the pointer; once it stands on the
/// slide the pointer's next move follows it, the pointer resting there already or not.
#[test]
fn a_shape_not_on_the_slide_yet_has_no_link() {
    let appear = r#"<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst><p:par><p:cTn id="3" fill="hold"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="4" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="5" presetID="1" presetClass="entr" presetSubtype="0" fill="hold" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:set><p:cBhvr><p:cTn id="6" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="900"/></p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn><p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst><p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq></p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>"#;
    let deck = package([&bar(900, &hover(LAST), ""), "", ""], "", appear);
    let mut show = Show::of(deck, View::Show);
    show.point(OFF);
    assert_eq!(show.point(ON), Some(0), "nothing stands there");
    show.frame(vec![Event::Key {
        key: Key::ArrowRight,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }]);
    show.settled();
    assert_eq!(show.viewer.showing(), Some(0), "the step brought it in");
    // The pointer rests where it came on: its next move is the first that finds the link.
    let moved = ON + vec2(1.0, 0.0);
    assert_eq!(show.point(moved), Some(2), "and its link with it");
}

/// With the pen on, the pointer draws and follows no link.
#[test]
fn a_tool_of_the_show_keeps_the_pointer_from_the_links() {
    let deck = package([&bar(900, &hover(NEXT), ""), "", ""], "", "");
    let mut show = Show::of(deck, View::Show);
    show.point(OFF);
    let mac = show.ctx.os() == OperatingSystem::Mac;
    show.frame(vec![Event::Key {
        key: Key::P,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers {
            mac_cmd: mac,
            ctrl: !mac,
            command: true,
            ..Modifiers::NONE
        },
    }]);
    show.frame(Vec::new());
    assert_eq!(show.point(ON), Some(0));
}
