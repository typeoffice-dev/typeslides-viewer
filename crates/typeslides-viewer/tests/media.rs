//! Media in the show (viewer.md 「보기」 미디어): a press on a video or a sound plays it through
//! the media host, the media controls and the media commands act on it, and leaving its slide
//! or ending the show stops it. The host is a recorder; the snapshot `show_media_bar` is the
//! frame 「뷰어 · 슬라이드 쇼 · 미디어 컨트롤」.
//!
//! | Frame | Snapshot |
//! | --- | --- |
//! | 「뷰어 · 슬라이드 쇼 · 미디어 컨트롤」 | `media_controls` |
//! | 「뷰어 · 슬라이드 쇼 · 미디어 일시 중지」 | `media_paused` |
//! | 「뷰어 · 슬라이드 쇼 · 음소거한 미디어」 | `media_muted` |

use crate::support;
use typecore_look::fit as pseudo;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use egui::accesskit::Role;
use egui::os::OperatingSystem;
use egui::{
    Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, ViewportCommand, ViewportId, pos2,
    vec2,
};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use support::media::{CLIP, Recorder, TONE};
use support::{Framed, framed, scratch, settle};
use typecore_app::AppCore;
use typecore_app::dispatch::DispatchCore;
use typecore_commands::Input;
use typecore_l10n::Language;
use typecore_session::Session;
use typeslides_doc::ENTRY;
use typeslides_session::SlidesSession;
use typeslides_viewer::commands::ViewerCommand;
use typeslides_viewer::commands::{Command, Need, commands};
use typeslides_viewer::media::{HostCommand, MediaFile, MediaKind, PlayerId};
use typeslides_viewer::presenter::{DisplayHost, DisplayInfo};
use typeslides_viewer::{View, Viewer, give_hidden_frames};

const SCREEN: (f32, f32) = (1280.0, 720.0);

/// The screen point of the centre of a frame in cm of the slide, the slide filling the screen.
fn centre((x, y, w, h): (f32, f32, f32, f32)) -> Pos2 {
    let scale = SCREEN.0 / 33.867;
    pos2((x + w / 2.0) * scale, (y + h / 2.0) * scale)
}

/// The main display and one for the audience.
struct TwoDisplays;

impl DisplayHost for TwoDisplays {
    fn displays(&self) -> Vec<DisplayInfo> {
        [("Built-in", true), ("Projector", false)]
            .map(|(name, main)| DisplayInfo {
                name: name.to_owned(),
                main,
            })
            .to_vec()
    }
}

/// The media deck's show on its first slide, with a recording host, settled.
fn show(name: &str) -> (Harness<'static, Framed>, Recorder) {
    show_on(name, None, Recorder::default())
}

/// [`show`], with the displays `displays` reads and the host `recorder`.
fn show_on(
    name: &str,
    displays: Option<Arc<dyn DisplayHost>>,
    recorder: Recorder,
) -> (Harness<'static, Framed>, Recorder) {
    let dir = scratch(name);
    let root = support::media::write(&dir, "deck");
    let files = typeslides_doc::read_folder(&root).unwrap();
    let mut viewer = Viewer::new(Session::view_files(
        files,
        ENTRY,
        Some(support::common::app_fonts()),
    ));
    viewer.set_app_data(support::app_data(&dir));
    viewer.set_media_host(Arc::new(recorder.clone()));
    if let Some(displays) = displays {
        viewer.set_display_host(displays);
    }
    viewer.set_view(View::Show);
    let mut h = framed(viewer, Language::Korean, SCREEN);
    settle(&mut h, |s| &s.viewer);
    assert_eq!(h.state().viewer.showing(), Some(0));
    (h, recorder)
}

fn press(h: &mut Harness<'static, Framed>, at: Pos2) {
    h.event(Event::PointerMoved(at));
    h.step();
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.step();
    }
    // Media playing asks for frames: a fixed number of them, not a run to rest.
    h.run_steps(4);
}

fn point(h: &mut Harness<'static, Framed>, at: Pos2) {
    h.event(Event::PointerMoved(pos2(at.x - 3.0, at.y)));
    h.step();
    h.event(Event::PointerMoved(at));
    h.run_steps(4);
}

fn run(h: &mut Harness<'static, Framed>, command: Command) -> bool {
    let ctx = h.ctx.clone();
    let ran = h.state_mut().viewer.run(&ctx, command);
    h.run_steps(4);
    ran
}

fn starts(commands: &[HostCommand]) -> Vec<(&PlayerId, MediaKind, String)> {
    commands
        .iter()
        .filter_map(|c| match c {
            HostCommand::Start { id, kind, file, .. } => {
                let name = match file {
                    MediaFile::Bytes { name, .. } => name.clone(),
                    other => format!("{other:?}"),
                };
                Some((id, *kind, name))
            }
            _ => None,
        })
        .collect()
}

/// With the show on a display of its own the host is told that display, which the player fills,
/// and the video has no place in the window; with one display it stands where its shape does.
#[test]
fn a_video_plays_on_the_display_the_audience_sees() {
    for (name, displays, on) in [
        ("media-one-display", None, None),
        (
            "media-two-displays",
            Some(Arc::new(TwoDisplays) as Arc<dyn DisplayHost>),
            Some(1),
        ),
    ] {
        let (mut h, recorder) = show_on(name, displays, Recorder::default());
        recorder.take();
        press(&mut h, centre(CLIP));
        let commands = recorder.take();
        let told: Vec<Option<usize>> = commands
            .iter()
            .filter_map(|c| match c {
                HostCommand::Start { display, .. } => Some(*display),
                _ => None,
            })
            .collect();
        assert_eq!(told, [on], "{name}: {commands:?}");
        let placed = commands
            .iter()
            .any(|c| matches!(c, HostCommand::Place { rect: Some(_), .. }));
        assert_eq!(placed, on.is_none(), "{name}: {commands:?}");
    }
}

/// Swapping the displays while a video plays takes it to the audience's new display, once.
#[test]
fn a_video_playing_follows_the_audience_to_the_other_display() {
    let (mut h, recorder) = show_on(
        "media-swapped",
        Some(Arc::new(TwoDisplays)),
        Recorder::default(),
    );
    press(&mut h, centre(CLIP));
    assert!(run(&mut h, Command::Product(ViewerCommand::ShowPresenter)));
    recorder.take();
    assert!(run(&mut h, Command::Product(ViewerCommand::SwapDisplays)));
    let told: Vec<usize> = recorder
        .take()
        .iter()
        .filter_map(|c| match c {
            HostCommand::Display { display, .. } => Some(*display),
            _ => None,
        })
        .collect();
    assert_eq!(told, [0]);
}

#[test]
fn a_press_on_a_video_plays_it_through_the_host_and_another_pauses_it() {
    let (mut h, recorder) = show("media-press-video");
    recorder.take();
    press(&mut h, centre(CLIP));
    let commands = recorder.take();
    let started = starts(&commands);
    assert_eq!(started.len(), 1, "{commands:?}");
    assert_eq!(started[0].1, MediaKind::Video);
    assert!(started[0].2.ends_with("clip.mp4"), "{started:?}");
    assert!(
        commands
            .iter()
            .any(|c| matches!(c, HostCommand::Place { rect: Some(_), .. })),
        "the video is placed where its shape stands: {commands:?}"
    );
    let media = h.state().viewer.show_media();
    assert_eq!(media.len(), 1);
    assert!(!media[0].paused);
    press(&mut h, centre(CLIP));
    let commands = recorder.take();
    assert!(
        commands
            .iter()
            .any(|c| matches!(c, HostCommand::Pause { .. })),
        "{commands:?}"
    );
    assert!(h.state().viewer.show_media()[0].paused);
    assert_eq!(
        h.state().viewer.showing(),
        Some(0),
        "the presses did not step on"
    );
}

#[test]
fn a_player_the_person_closed_stops_the_media_and_a_press_plays_it_again() {
    let (mut h, recorder) = show("media-closed-player");
    recorder.take();
    press(&mut h, centre(CLIP));
    let commands = recorder.take();
    let id = starts(&commands)[0].0.clone();
    assert_eq!(h.state().viewer.show_media().len(), 1);
    recorder.close(id.clone());
    h.run_steps(4);
    assert!(
        h.state().viewer.show_media().is_empty(),
        "the media the person closed is not playing"
    );
    assert!(
        recorder
            .take()
            .iter()
            .any(|c| matches!(c, HostCommand::Stop { id: stopped } if *stopped == id)),
        "the host is told to let its player go"
    );
    // A press plays it again; a show that took it for playing would pause it.
    press(&mut h, centre(CLIP));
    let commands = recorder.take();
    assert_eq!(starts(&commands).len(), 1, "{commands:?}");
    assert!(
        !commands
            .iter()
            .any(|c| matches!(c, HostCommand::Pause { .. })),
        "{commands:?}"
    );
}

#[test]
fn a_press_on_a_sound_plays_it_and_its_end_lets_it_go() {
    let (mut h, recorder) = show("media-press-sound");
    recorder.take();
    press(&mut h, centre(TONE));
    let commands = recorder.take();
    let started = starts(&commands);
    assert_eq!(started.len(), 1, "{commands:?}");
    assert_eq!(started[0].1, MediaKind::Audio);
    assert!(started[0].2.ends_with("tone.mp3"));
    let id = started[0].0.clone();
    recorder.end(id);
    h.run_steps(4);
    assert!(h.state().viewer.show_media().is_empty(), "the sound ended");
}

/// A system player takes seconds to open a file, and as long again on another display: the media's
/// length counts while it plays, so its end is played too.
#[test]
fn a_media_is_over_its_length_after_its_player_plays() {
    let tells = Recorder {
        tells: true,
        ..Recorder::default()
    };
    let (mut h, recorder) = show_on("media-slow-player", None, tells);
    let pass = |h: &mut Harness<'static, Framed>, seconds: f64| {
        h.input_mut().time = Some(h.ctx.input(|i| i.time) + seconds);
        h.run_steps(2);
    };
    let stops = |recorder: &Recorder| {
        let commands = recorder.take();
        commands
            .iter()
            .any(|c| matches!(c, HostCommand::Stop { .. }))
    };
    recorder.take();
    press(&mut h, centre(TONE));
    let id = starts(&recorder.take())[0].0.clone();
    // The sound is 1.044 s long.
    pass(&mut h, 3.0);
    assert!(!stops(&recorder), "the player has not played it yet");
    assert_eq!(h.state().viewer.show_media()[0].at, 0.0);
    recorder.begin(id);
    h.run_steps(2);
    pass(&mut h, 0.5);
    assert!(!stops(&recorder), "it plays");
    pass(&mut h, 1.0);
    assert!(stops(&recorder), "it is over");
}

/// A player takes a moment to play on after a pause and from another point too: the media's length
/// counts from then on.
#[test]
fn a_media_counts_from_when_its_player_plays_on_after_a_pause_or_a_move() {
    let tells = Recorder {
        tells: true,
        ..Recorder::default()
    };
    let (mut h, recorder) = show_on("media-slow-resume", None, tells);
    let pass = |h: &mut Harness<'static, Framed>, seconds: f64| {
        h.input_mut().time = Some(h.ctx.input(|i| i.time) + seconds);
        h.run_steps(2);
        h.state().viewer.show_media()[0].at
    };
    // The player's word comes a while after the command, and the media stands until then.
    let plays_on = |h: &mut Harness<'static, Framed>, id: &PlayerId, what: &str| {
        let stands = pass(h, 0.0);
        assert_eq!(pass(h, 0.3), stands, "{what}: the player does not play yet");
        recorder.begin(id.clone());
        h.run_steps(2);
        let plays = pass(h, 0.3);
        assert!(plays >= stands + 300.0, "{what}: {plays} after {stands}");
        plays
    };
    press(&mut h, centre(CLIP));
    let id = starts(&recorder.take())[0].0.clone();
    let played = plays_on(&mut h, &id, "the start");

    let pause = Command::Product(ViewerCommand::MediaPlayPause);
    assert!(run(&mut h, pause));
    let paused = pass(&mut h, 0.3);
    assert_eq!(pass(&mut h, 0.3), paused, "it is paused");
    assert!(run(&mut h, pause));
    let commands = recorder.take();
    assert!(
        commands
            .iter()
            .any(|c| matches!(c, HostCommand::Resume { .. })),
        "{commands:?}"
    );
    let played = plays_on(&mut h, &id, "the end of the pause").max(played);

    assert!(run(&mut h, Command::Product(ViewerCommand::MediaSeekBack)));
    let commands = recorder.take();
    let to = commands.iter().find_map(|c| match c {
        HostCommand::Seek { to, .. } => Some(*to),
        _ => None,
    });
    assert!(to.is_some_and(|to| to < played), "{commands:?}");
    plays_on(&mut h, &id, "the move");
}

/// Whether the app's logic, run at `now`, gives the show's window a frame while it is hidden.
fn gives_hidden_frame(h: &Harness<'static, Framed>, now: Instant) -> bool {
    h.ctx
        .run_logic(&RawInput::default(), |ctx| give_hidden_frames(ctx, now))
        .viewport_commands
        .get(&ViewportId::ROOT)
        .is_some_and(|c| c.contains(&ViewportCommand::RequestPaintWhileHidden))
}

/// A video of a system player over the only display hides the show's window, for which no frame is
/// drawn of itself: the show asks for them while the video plays, so its keys and its time go on.
/// They stand 100 ms apart however often the logic runs, and none is given that no frame asked for.
/// Once the video is over, its player was closed or the show ended, a hidden window rests again
/// after the frame asked for last.
#[test]
fn a_show_asks_for_hidden_frames_while_a_video_covers_its_only_display() {
    type Over = fn(&mut Harness<'static, Framed>, &Recorder, PlayerId);
    let overs: [(&str, Over); 3] = [
        ("media-hides-end", |_, recorder, id| recorder.end(id)),
        ("media-hides-close", |_, recorder, id| recorder.close(id)),
        ("media-hides-esc", |h, _, _| h.key_press(Key::Escape)),
    ];
    for (name, over) in overs {
        let host = Recorder {
            tells: true,
            hides: true,
            ..Recorder::default()
        };
        let (mut h, recorder) = show_on(name, None, host);
        let mut now = Instant::now();
        assert!(!gives_hidden_frame(&h, now), "{name}: nothing plays");
        recorder.take();
        press(&mut h, centre(CLIP));
        let id = starts(&recorder.take())[0].0.clone();
        recorder.begin(id.clone());
        for _ in 0..3 {
            h.step();
            assert!(gives_hidden_frame(&h, now), "{name}: the video plays");
            now += Duration::from_millis(100);
            assert!(!gives_hidden_frame(&h, now), "{name}: none asked for it");
            h.step();
            let soon = now - Duration::from_millis(1);
            assert!(!gives_hidden_frame(&h, soon), "{name}: it is not due");
        }
        over(&mut h, &recorder, id);
        h.run_steps(2);
        gives_hidden_frame(&h, now);
        for _ in 0..3 {
            h.step();
            now += Duration::from_millis(100);
            assert!(!gives_hidden_frame(&h, now), "{name}: the video is over");
        }
    }
}

/// The host closes a video's file after the show stopped it, and says only then whether the player was
/// the app in front. The show, whose window is hidden still, asks for its frames until then: with the
/// player in front it takes the keyboard back, which brings its window in sight; when the person went
/// to another app meanwhile it leaves that one in front. Either way it asks for no more frames.
#[test]
fn a_hidden_show_asks_for_frames_until_the_host_has_closed_the_video() {
    for (name, player_in_front) in [("media-hides-focus", true), ("media-hides-away", false)] {
        let host = Recorder {
            tells: true,
            hides: true,
            ..Recorder::default()
        };
        let (mut h, recorder) = show_on(name, None, host);
        recorder.take();
        press(&mut h, centre(CLIP));
        let id = starts(&recorder.take())[0].0.clone();
        recorder.begin(id.clone());
        h.step();
        if let Some(window) = h.input_mut().viewports.get_mut(&ViewportId::ROOT) {
            (window.minimized, window.occluded) = (Some(false), Some(true));
        }
        recorder.close(id);
        recorder.closes.store(true, Ordering::Relaxed);
        let takes = |h: &Harness<'static, Framed>| {
            h.output().viewport_output[&ViewportId::ROOT]
                .commands
                .contains(&ViewportCommand::Focus)
        };
        let mut now = Instant::now();
        for _ in 0..3 {
            h.step();
            assert!(gives_hidden_frame(&h, now), "{name}: the file is closing");
            assert!(!takes(&h), "{name}: the host has not said yet");
            now += Duration::from_millis(100);
        }
        let playing = h.state().viewer.show_media();
        assert!(playing.is_empty(), "{name}: the video is over");
        recorder.focus.store(player_in_front, Ordering::Relaxed);
        recorder.closes.store(false, Ordering::Relaxed);
        h.step();
        assert_eq!(takes(&h), player_in_front, "{name}");
        h.step();
        assert!(!gives_hidden_frame(&h, now), "{name}: it asks for no more");
    }
}

/// A video on another display and a sound leave the show's window in sight, and so does a host that
/// plays in the window itself.
#[test]
fn a_show_whose_window_no_video_hides_asks_for_no_hidden_frames() {
    let two: Arc<dyn DisplayHost> = Arc::new(TwoDisplays);
    for (name, displays, hides, at) in [
        ("media-beside", Some(two), true, CLIP),
        ("media-sound", None, true, TONE),
        ("media-inside", None, false, CLIP),
    ] {
        let host = Recorder {
            tells: true,
            hides,
            ..Recorder::default()
        };
        let (mut h, recorder) = show_on(name, displays, host);
        recorder.take();
        press(&mut h, centre(at));
        let id = starts(&recorder.take())[0].0.clone();
        recorder.begin(id);
        for _ in 0..3 {
            h.step();
            assert!(
                !h.state().viewer.show_media().is_empty(),
                "{name}: it plays"
            );
            assert!(!gives_hidden_frame(&h, Instant::now()), "{name}");
        }
    }
}

#[test]
fn the_media_controls_show_over_the_media_and_pause_it() {
    let (mut h, recorder) = show("media-controls");
    press(&mut h, centre(CLIP));
    recorder.take();
    point(&mut h, centre(CLIP));
    let pause = h.get_by_role_and_label(Role::Button, "일시 중지");
    pause.click();
    h.run_steps(4);
    let commands = recorder.take();
    assert!(
        commands
            .iter()
            .any(|c| matches!(c, HostCommand::Pause { .. })),
        "{commands:?}"
    );
    h.get_by_role_and_label(Role::Button, "재생");
    h.get_by_role_and_label(Role::Slider, "재생 위치");
    h.get_by_role_and_label(Role::Button, "음소거").click();
    h.run_steps(4);
    assert!(h.state().viewer.show_media()[0].mute);
    h.snapshot("show_media_bar");
}

#[test]
fn the_media_commands_act_on_the_media_playing() {
    let (mut h, recorder) = show("media-commands");
    assert!(
        !h.state()
            .viewer
            .enabled(Command::Product(ViewerCommand::MediaPlayPause)),
        "nothing plays"
    );
    press(&mut h, centre(CLIP));
    recorder.take();
    let clip = h.state().viewer.show_media()[0].id.clone();
    assert!(run(&mut h, Command::Product(ViewerCommand::MediaPlayPause)));
    assert!(h.state().viewer.show_media()[0].paused);
    assert!(run(
        &mut h,
        Command::Product(ViewerCommand::MediaVolumeDown)
    ));
    let volume = h.state().viewer.show_media()[0].volume;
    assert!((volume - 0.7).abs() < 1e-9, "80 % less 10: {volume}");
    assert!(run(&mut h, Command::Product(ViewerCommand::MediaMute)));
    assert!(h.state().viewer.show_media()[0].mute);
    assert!(run(
        &mut h,
        Command::Product(ViewerCommand::MediaSeekForward)
    ));
    assert!(run(&mut h, Command::Product(ViewerCommand::MediaStop)));
    let commands = recorder.take();
    assert!(
        commands
            .iter()
            .any(|c| matches!(c, HostCommand::Stop { id } if *id == clip)),
        "{commands:?}"
    );
    assert!(h.state().viewer.show_media().is_empty());
}

/// Every chord of every media command runs it on the media playing, as the host's command shows.
/// The bookmark commands have no bookmark to go to on this deck: the end-to-end scenarios
/// (desktop/show-media-features, web/show-media-features) press them on a video with bookmarks.
#[test]
fn every_media_command_runs_from_each_of_its_keys() {
    let media = commands().filter(|s| s.product.when.needs == Need::Media);
    let mut ran = 0;
    for spec in media {
        if matches!(
            spec.command,
            Command::Product(ViewerCommand::MediaNextBookmark)
                | Command::Product(ViewerCommand::MediaPreviousBookmark)
        ) {
            continue;
        }
        for input in spec.inputs {
            let Input::Chord(chord) = input else {
                continue;
            };
            let (mut h, recorder) = show(&format!("media-keys-{}", spec.id));
            press(&mut h, centre(CLIP));
            recorder.take();
            let mac = h.ctx.os() == OperatingSystem::Mac;
            h.event(Event::Key {
                key: chord.key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers {
                    alt: chord.alt,
                    shift: chord.shift,
                    ctrl: chord.command && !mac,
                    mac_cmd: chord.command && mac,
                    command: chord.command,
                },
            });
            h.run_steps(4);
            let sent = recorder.take();
            let answered = sent.iter().any(|c| match spec.command {
                Command::Product(ViewerCommand::MediaPlayPause) => {
                    matches!(c, HostCommand::Pause { .. })
                }
                Command::Product(ViewerCommand::MediaStop) => matches!(c, HostCommand::Stop { .. }),
                Command::Product(ViewerCommand::MediaSeekForward)
                | Command::Product(ViewerCommand::MediaSeekBack) => {
                    matches!(c, HostCommand::Seek { .. })
                }
                Command::Product(ViewerCommand::MediaVolumeUp)
                | Command::Product(ViewerCommand::MediaVolumeDown)
                | Command::Product(ViewerCommand::MediaMute) => {
                    matches!(c, HostCommand::Gain { .. })
                }
                other => panic!("{other:?} is not a media command this test knows"),
            });
            assert!(answered, "{:?} from {chord:?}: {sent:?}", spec.command);
            ran += 1;
        }
    }
    assert_eq!(ran, 7, "seven media commands with a chord each");
}

#[test]
fn leaving_the_slide_and_ending_the_show_stop_the_media() {
    let (mut h, recorder) = show("media-leave");
    press(&mut h, centre(CLIP));
    recorder.take();
    assert!(run(&mut h, Command::Product(ViewerCommand::Next)));
    assert_eq!(h.state().viewer.showing(), Some(1));
    let commands = recorder.take();
    assert!(
        commands
            .iter()
            .any(|c| matches!(c, HostCommand::Stop { .. })),
        "the video plays one slide: {commands:?}"
    );
    let (mut h, recorder) = show("media-end");
    press(&mut h, centre(TONE));
    recorder.take();
    assert!(run(&mut h, Command::Product(ViewerCommand::EndShow)));
    let commands = recorder.take();
    assert!(
        commands
            .iter()
            .any(|c| matches!(c, HostCommand::Stop { .. })),
        "{commands:?}"
    );
}

#[test]
fn the_media_controls_fit_in_every_language() {
    pseudo::every_language(|language| {
        let (mut h, _recorder) = show(&format!("media-fit-{language:?}"));
        h.state_mut().viewer.set_language(language);
        press(&mut h, centre(CLIP));
        point(&mut h, centre(CLIP));
        for node in h.query_all_by_role(Role::Button) {
            let r = node.rect();
            assert!(r.width() >= 1.0 && r.height() >= 1.0);
        }
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(SCREEN.0, SCREEN.1));
        pseudo::assert_fits(h.output(), screen, &format!("media controls, {language:?}"));
    });
}

/// What a host reads of a show's media in the frameless state: each player by name and kind,
/// whether it is paused and whether it is muted, and none once it stops.
#[test]
fn a_frameless_show_state_lists_the_media_playing_paused_and_muted() {
    let (mut h, _recorder) = show("media-frameless-state");
    h.state_mut().viewer.set_frameless(true);
    h.run_steps(2);
    assert!(
        h.state()
            .viewer
            .frame_state()
            .show
            .unwrap()
            .media
            .is_empty(),
        "nothing plays yet"
    );
    press(&mut h, centre(CLIP));
    let listed = h.state().viewer.frame_state().show.unwrap().media;
    assert_eq!(listed.len(), 1, "{listed:?}");
    assert_eq!(
        (listed[0].kind, listed[0].paused, listed[0].muted),
        ("video", false, false)
    );
    assert!(listed[0].id.starts_with("media/0/"), "{}", listed[0].id);
    assert!(run(&mut h, Command::Product(ViewerCommand::MediaPlayPause)));
    assert!(h.state().viewer.frame_state().show.unwrap().media[0].paused);
    assert!(run(&mut h, Command::Product(ViewerCommand::MediaMute)));
    assert!(h.state().viewer.frame_state().show.unwrap().media[0].muted);
    assert!(run(&mut h, Command::Product(ViewerCommand::MediaStop)));
    assert!(
        h.state()
            .viewer
            .frame_state()
            .show
            .unwrap()
            .media
            .is_empty()
    );
}

/// Playing a video, leaving its slide and coming back to it K times leaves none of the media
/// playing and holds no more than one player at a time: every player started was stopped, and
/// the viewer's list of players is where it began.
#[test]
fn playing_and_leaving_a_slide_k_times_holds_one_player_at_most_and_none_after() {
    const K: usize = 12;
    let (mut h, recorder) = show("media-k-times");
    recorder.take();
    let (mut started, mut stopped) = (0usize, 0usize);
    let mut count = |commands: Vec<HostCommand>| {
        started += commands
            .iter()
            .filter(|c| matches!(c, HostCommand::Start { .. }))
            .count();
        stopped += commands
            .iter()
            .filter(|c| matches!(c, HostCommand::Stop { .. }))
            .count();
    };
    for round in 0..K {
        press(&mut h, centre(CLIP));
        let playing = h.state().viewer.frame_state().show.unwrap().media.len();
        assert_eq!(playing, 1, "round {round}: the video plays");
        count(recorder.take());
        // Another slide: the video stops with its slide.
        assert!(run(&mut h, Command::Product(ViewerCommand::Next)));
        assert_eq!(h.state().viewer.showing(), Some(1), "round {round}");
        let playing = h.state().viewer.frame_state().show.unwrap().media.len();
        assert_eq!(playing, 0, "round {round}: nothing plays on the next slide");
        count(recorder.take());
        assert!(run(&mut h, Command::Product(ViewerCommand::Previous)));
        assert_eq!(h.state().viewer.showing(), Some(0), "round {round}");
        count(recorder.take());
    }
    assert_eq!(started, K, "one player a round");
    assert_eq!(started, stopped, "every player started was stopped");
}

/// The media deck as the frames' show draws it: its title and its video named as the frames name
/// them, on the frame's display.
fn show_of_frames(name: &str, frame: &str) -> (Harness<'static, Framed>, Recorder) {
    let dir = scratch(name);
    let root = support::media::write(&dir, "deck");
    let slide = root.join("slides/clip.tsx");
    let source = std::fs::read_to_string(&slide).unwrap();
    std::fs::write(
        &slide,
        source
            .replace("<Title>Media</Title>", "<Title>분기 소개</Title>")
            .replace("descr=\"Clip\"", "descr=\"분기 소개 영상\""),
    )
    .unwrap();
    let files = typeslides_doc::read_folder(&root).unwrap();
    let mut viewer = Viewer::new(Session::view_files(
        files,
        ENTRY,
        Some(support::common::app_fonts()),
    ));
    viewer.set_app_data(support::app_data(&dir));
    let recorder = Recorder::default();
    viewer.set_media_host(Arc::new(recorder.clone()));
    viewer.set_view(View::Show);
    let mut h = framed(viewer, Language::Korean, support::board::window(frame));
    settle(&mut h, |s| &s.viewer);
    (h, recorder)
}

/// The slide's width in the frame's display, which the video's place is read against.
fn at_frame(h: &Harness<'static, Framed>, (x, y, w, hh): (f32, f32, f32, f32)) -> Pos2 {
    let screen = h.ctx.content_rect();
    let scale = screen.width() / 33.867;
    pos2((x + w / 2.0) * scale, (y + hh / 2.0) * scale)
}

fn media_frame(h: &mut Harness<'static, Framed>, frame: &str, snapshot: &str) {
    // The frames' time stamp is the example's: the host plays nothing here.
    let options = support::board::Options::new().ignore(&["0:*"]);
    support::board::hold(h, frame, &options);
    h.snapshot(snapshot);
}

#[test]
fn the_controls_stand_under_the_video_while_the_pointer_is_over_it_snapshot() {
    let frame = "뷰어 · 슬라이드 쇼 · 미디어 컨트롤";
    let (mut h, _recorder) = show_of_frames("media-frame-controls", frame);
    let at = at_frame(&h, CLIP);
    press(&mut h, at);
    point(&mut h, at);
    h.get_by_role_and_label(Role::Button, "일시 중지");
    media_frame(&mut h, frame, "media_controls");
}

#[test]
fn a_paused_video_offers_to_play_snapshot() {
    let frame = "뷰어 · 슬라이드 쇼 · 미디어 일시 중지";
    let (mut h, _recorder) = show_of_frames("media-frame-paused", frame);
    let at = at_frame(&h, CLIP);
    press(&mut h, at);
    point(&mut h, at);
    h.get_by_role_and_label(Role::Button, "일시 중지").click();
    h.run_steps(4);
    h.get_by_role_and_label(Role::Button, "재생");
    media_frame(&mut h, frame, "media_paused");
}

#[test]
fn a_muted_video_offers_to_unmute_snapshot() {
    let frame = "뷰어 · 슬라이드 쇼 · 음소거한 미디어";
    let (mut h, _recorder) = show_of_frames("media-frame-muted", frame);
    let at = at_frame(&h, CLIP);
    press(&mut h, at);
    point(&mut h, at);
    assert!(run(&mut h, Command::Product(ViewerCommand::MediaMute)));
    point(&mut h, at);
    h.get_by_role_and_label(Role::Button, "음소거 해제");
    media_frame(&mut h, frame, "media_muted");
}
