//! What comes on the slide shown while its show runs (playback.md 「슬라이드에서 일어난 일」): a press
//! on a shape an effect waits for, a step taken back, and the media the slide's steps play.

use std::sync::Arc;

use typecore_draw::NodeKey;
use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typecore_ooxml::read_fragment;
use typeslides_model::deck::Deck;
use typeslides_model::schema::p;
use typeslides_playback::{Heard, Input, PlayerCommand, PlayerId, Position, SlideTimeline};

use super::play::{Drawn, Playback};
use crate::test_decks::deck;

const NS: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main""#;

/// A box `spid`, `x` EMU from the left.
fn shape(spid: u32, x: i64) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{spid}" name="Shape {spid}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{x}" y="2540000"/><a:ext cx="2540000" cy="1270000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:sp>"#
    )
}

/// A sound object, spid 4, of the file `ppt/media/tone.wav`.
const SOUND: &str = r#"<p:pic><p:nvPicPr><p:cNvPr id="4" name="Tone"/><p:cNvPicPr/><p:nvPr><a:audioFile r:link="rIdA"/><p:extLst><p:ext uri="{DAA4B4D4-6D71-4841-9C94-3DE7FCFB9230}"><p14:media r:embed="rIdM"/></p:ext></p:extLst></p:nvPr></p:nvPicPr><p:blipFill/><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="812800" cy="812800"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#;

/// A step a click starts, playing `effect`; its time nodes are `id` and the one after it.
fn click(id: u32, effect: &str) -> String {
    format!(
        r#"<p:par><p:cTn id="{id}" fill="hold"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="{}" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>{effect}</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par>"#,
        id + 1
    )
}

/// The box 3 turning once in 10 s, until the box 2 is clicked.
fn turn(id: u32) -> String {
    format!(
        r#"<p:par><p:cTn id="{id}" presetID="8" presetClass="emph" presetSubtype="0" fill="hold" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:endCondLst><p:cond evt="onClick" delay="0"><p:tgtEl><p:spTgt spid="2"/></p:tgtEl></p:cond></p:endCondLst><p:childTnLst><p:animRot by="21600000"><p:cBhvr><p:cTn id="{}" dur="10000" fill="hold"/><p:tgtEl><p:spTgt spid="3"/></p:tgtEl><p:attrNameLst><p:attrName>r</p:attrName></p:attrNameLst></p:cBhvr></p:animRot></p:childTnLst></p:cTn></p:par>"#,
        id + 1
    )
}

/// The sound 4 played from its start.
fn sound(id: u32) -> String {
    sound_of(id, 4)
}

/// The sound `spid` played from its start.
fn sound_of(id: u32, spid: u32) -> String {
    format!(
        r#"<p:par><p:cTn id="{id}" presetID="1" presetClass="mediacall" presetSubtype="0" fill="hold" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:cmd type="call" cmd="playFrom(0.0)"><p:cBhvr><p:cTn id="{}" dur="9000" fill="hold"/><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cBhvr></p:cmd></p:childTnLst></p:cTn></p:par>"#,
        id + 1
    )
}

/// A deck whose first slide holds the boxes 2 and 3 and the sound 4, played by `clicks`.
fn played_by(clicks: &[String]) -> Deck {
    played_for("", clicks)
}

/// [`played_by`], the first slide of the `transition` given.
fn played_for(transition: &str, clicks: &[String]) -> Deck {
    played_across(1, transition, clicks)
}

/// [`played_for`], the sound heard across `slides` slides.
fn played_across(slides: u32, transition: &str, clicks: &[String]) -> Deck {
    played_among(SOUND, slides, transition, clicks)
}

/// [`played_across`], the first slide holding `sounds` in the place of the sound 4.
fn played_among(sounds: &str, slides: u32, transition: &str, clicks: &[String]) -> Deck {
    let mut deck = deck(
        r#"    <Slide layout="l" key="a" />
    <Slide layout="l" key="b" />"#,
    );
    let xml = format!(
        r#"<p:sld {NS}><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{}{}{sounds}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>{transition}<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst>{}</p:childTnLst></p:cTn><p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst><p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq><p:audio><p:cMediaNode vol="80000" numSld="{slides}"><p:cTn id="90" fill="hold" display="0"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="4"/></p:tgtEl></p:cMediaNode></p:audio></p:childTnLst></p:cTn></p:par></p:tnLst></p:timing></p:sld>"#,
        shape(2, 1_016_000),
        shape(3, 7_620_000),
        clicks.concat()
    );
    let slide = Arc::make_mut(&mut deck.slides[0]);
    slide.slide = read_fragment::<p::Slide>(xml.as_bytes()).expect("the slide reads");
    for (id, kind) in [("rIdA", RelKind::Audio), ("rIdM", RelKind::Media)] {
        slide.rels.push(Relationship {
            id: id.into(),
            kind,
            target: RelTarget::Asset("ppt/media/tone.wav".into()),
        });
    }
    deck
}

/// The show of `deck`, its first frame drawn at 0 s.
fn begun(deck: &Deck) -> Playback {
    let mut show = Playback::new(deck, 0, false, false, 0);
    show.tick(deck, 0.0);
    show
}

/// The step the show stands in on the first slide.
fn step(show: &Playback) -> usize {
    match show.position() {
        Position::Step { slide: 0, step, .. } => *step,
        other => panic!("on the first slide, not {other:?}"),
    }
}

/// How far the box 3 is turned in the frame the show draws.
fn angle(show: &mut Playback, deck: &Deck) -> f64 {
    let Drawn::Step { timeline, at, .. } = show.drawn(deck) else {
        panic!("a step is drawn");
    };
    timeline.state(&at).shapes["3"].rot
}

/// Where in its file each start since the last call plays from, and the stops, in order.
fn starts_and_stops(show: &mut Playback) -> Vec<Option<f64>> {
    let told = |command| match command {
        PlayerCommand::Start { from, .. } => Some(Some(from)),
        PlayerCommand::Stop { .. } => Some(None),
        _ => None,
    };
    show.media_commands().into_iter().filter_map(told).collect()
}

#[test]
fn a_press_on_a_shape_an_effect_waits_for_ends_the_effect_and_stays_the_shows_click() {
    let d = played_by(&[click(10, &turn(12)), click(20, &turn(22))]);
    let targets = SlideTimeline::read(&d, 0).expect("reads").targets().clone();
    let button = NodeKey::new(targets["2"].key.clone()).expect("a key");
    let mut show = begun(&d);
    assert!(show.follows_pointer(), "a shape of the slide is waited for");
    show.input(&d, Input::Click, Some(0.0));
    show.tick(&d, 1.0);
    assert_eq!(show.press(&d, &button), Heard::Noted);
    show.tick(&d, 3.0);
    assert!((angle(&mut show, &d) - 36.0).abs() < 1e-6, "stopped at 1 s");
    assert_eq!(step(&show), 1, "the press itself moves nothing on");
    show.input(&d, Input::Click, Some(3.0));
    assert_eq!(step(&show), 2);
}

#[test]
fn a_step_taken_back_stops_the_media_it_started_and_no_other() {
    let d = played_by(&[click(10, &sound(12)), click(20, &turn(22))]);
    let mut show = begun(&d);
    show.input(&d, Input::Click, Some(0.0));
    assert_eq!(starts_and_stops(&mut show), [Some(0.0)]);
    show.tick(&d, 1.0);
    show.input(&d, Input::Click, Some(1.0));
    show.input(&d, Input::Back, Some(1.0));
    assert_eq!(step(&show), 1);
    assert_eq!(starts_and_stops(&mut show), [], "the sound's step stands");
    show.tick(&d, 2.0);
    show.input(&d, Input::Back, Some(2.0));
    assert_eq!(step(&show), 0);
    assert_eq!(starts_and_stops(&mut show), [None]);
}

#[test]
fn media_read_again_plays_on_from_where_the_step_on_show_had_come_to() {
    let d = played_by(&[click(10, &sound(12))]);
    let mut show = begun(&d);
    show.input(&d, Input::Click, Some(0.0));
    show.tick(&d, 1.5);
    assert_eq!(starts_and_stops(&mut show), [Some(0.0)]);
    show.play_recorded(&d, false);
    show.tick(&d, 2.0);
    assert_eq!(starts_and_stops(&mut show), [None, Some(2000.0)]);
}

/// The player the show starts for the sound a click plays.
fn started(show: &mut Playback, deck: &Deck, now: f64) -> PlayerId {
    show.input(deck, Input::Click, Some(now));
    show.media_commands()
        .into_iter()
        .find_map(|c| match c {
            PlayerCommand::Start { id, .. } => Some(id),
            _ => None,
        })
        .expect("the sound starts")
}

#[test]
fn the_show_stands_while_a_player_opens_its_file() {
    let d = played_by(&[click(10, &sound(20))]);
    let mut show = Playback::new(&d, 0, false, false, 0);
    show.tick(&d, 0.0);
    show.tick(&d, 1.0);
    let id = started(&mut show, &d, 1.0);
    show.media_opens(&id, 1.0);
    show.tick(&d, 4.0);
    assert!(show.media_opening());
    assert_eq!(show.show_ms(), 1000);
    assert_eq!(show.wait(&d), None, "nothing is due until the player plays");
    show.media_began(&[id], 4.0);
    show.tick(&d, 6.0);
    assert!(!show.media_opening());
    assert_eq!(show.show_ms(), 3000);
    assert_eq!(show.media_states()[0].at, 2000.0);
    assert!(
        matches!(
            show.position(),
            Position::Step {
                step: 1,
                t: 2000,
                ..
            }
        ),
        "{:?}",
        show.position()
    );
}

/// A slide timed to its narration, as a recording writes it, goes on when the narration has been
/// heard to its end, however late its player came.
#[test]
fn a_slide_of_its_narrations_length_goes_on_when_the_narration_is_over() {
    let d = played_for(
        r#"<p:transition advClick="0" advTm="9000"/>"#,
        &[click(10, &sound(20))],
    );
    let on = |show: &Playback| match show.position() {
        Position::Step { slide, .. } | Position::Transition { slide, .. } => Some(*slide),
        Position::End => None,
    };
    let mut show = begun(&d);
    let id = started(&mut show, &d, 0.0);
    show.media_opens(&id, 0.0);
    show.tick(&d, 1.2);
    show.media_began(&[id], 1.2);
    show.tick(&d, 10.1);
    assert_eq!(on(&show), Some(0), "0.1 s of the narration are left");
    assert_eq!(show.media_states()[0].at, 8900.0);
    show.tick(&d, 10.3);
    assert_eq!(on(&show), Some(1), "the narration is over");
}

/// The narration of a slide whose pictures were drawn in the frame it came on in, and the slide's
/// time, run together from when its player plays: what the drawing took is over by then, and the
/// frame after it counts whole.
#[test]
fn a_narration_and_its_slide_end_together_however_long_the_slide_took_to_draw() {
    let d = played_for(
        r#"<p:transition advClick="0" advTm="9000"/>"#,
        &[click(10, &sound(20))],
    );
    let mut show = begun(&d);
    let id = started(&mut show, &d, 0.0);
    show.drawn_anew();
    show.media_opens(&id, 0.0);
    show.tick(&d, 3.0);
    show.media_began(&[id], 3.0);
    show.tick(&d, 3.5);
    assert_eq!(show.media_states()[0].at, 500.0);
    show.tick(&d, 11.9);
    assert_eq!(show.slide(), Some(0), "0.1 s of the narration are left");
    assert_eq!(show.media_states()[0].at, 8900.0);
    show.tick(&d, 12.0);
    assert_eq!(show.slide(), Some(1), "the narration is over");
}

/// The controls' move of a media that plays is one its player has to follow; a move of a paused one
/// plays nothing, and the show has nothing to wait for.
#[test]
fn a_move_by_the_controls_is_told_for_a_media_that_plays() {
    let d = played_by(&[click(10, &sound(20))]);
    let mut show = begun(&d);
    let id = started(&mut show, &d, 0.0);
    assert!(show.media_moved().is_empty(), "it was started, not moved");
    show.media_seek(&id, 500.0);
    assert_eq!(show.media_moved(), std::slice::from_ref(&id));
    assert!(show.media_moved().is_empty(), "told once");
    show.media_paused(&id, true);
    show.media_seek(&id, 250.0);
    assert!(show.media_moved().is_empty(), "it is paused");
}

/// A sound that plays on into the next slide is kept step with: a pause inside the transition counts
/// whole, as it does for the sound.
#[test]
fn a_pause_inside_a_transition_counts_whole_while_a_sound_plays() {
    let mut d = played_across(2, "", &[click(10, &sound(20))]);
    let fade = format!(
        r#"<p:sld {NS}><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:spTree></p:cSld><p:transition spd="fast"><p:fade/></p:transition></p:sld>"#
    );
    let fade = read_fragment::<p::Slide>(fade.as_bytes()).expect("the slide reads");
    Arc::make_mut(&mut d.slides[1]).slide.transition = fade.transition;
    let mut show = begun(&d);
    started(&mut show, &d, 0.0);
    show.tick(&d, 1.0);
    show.input(&d, Input::Click, Some(1.0));
    show.change_drawn();
    show.tick(&d, 1.2);
    assert!(
        matches!(
            show.position(),
            Position::Transition {
                slide: 1,
                t: 200,
                ..
            }
        ),
        "{:?}",
        show.position()
    );
    show.tick(&d, 1.6);
    assert!(
        matches!(
            show.position(),
            Position::Step {
                slide: 1,
                t: 100,
                ..
            }
        ),
        "{:?}",
        show.position()
    );
    assert_eq!(show.media_states()[0].at, 1600.0, "the sound goes on");
}

#[test]
fn a_show_waits_no_longer_for_a_player_that_does_not_come_or_that_it_stopped() {
    let d = played_by(&[click(10, &sound(20))]);
    let opened = || {
        let mut show = Playback::new(&d, 0, false, false, 0);
        show.tick(&d, 0.0);
        let id = started(&mut show, &d, 0.0);
        show.media_opens(&id, 0.0);
        (show, id)
    };
    let (mut show, _) = opened();
    show.tick(&d, 29.0);
    assert_eq!(show.show_ms(), 0);
    show.tick(&d, 30.0);
    show.tick(&d, 31.0);
    assert_eq!(show.show_ms(), 1000, "after 30 s");
    let (mut show, id) = opened();
    show.media_stop(&d, &id);
    show.tick(&d, 2.0);
    show.tick(&d, 3.0);
    assert_eq!(show.show_ms(), 1000, "stopped");
}

#[test]
fn more_sounds_than_play_at_a_time_are_told_once_each_time_the_slide_is_shown() {
    let spids = 100..200;
    let sounds: String = spids
        .clone()
        .map(|spid| SOUND.replace(r#"id="4""#, &format!(r#"id="{spid}""#)))
        .collect();
    let calls: String = spids
        .clone()
        .map(|spid| sound_of(1000 + 2 * spid, spid))
        .collect();
    let d = played_among(&sounds, 1, "", &[click(10, &calls)]);
    let mut show = begun(&d);
    assert_eq!(show.media_way_given(), None);
    show.input(&d, Input::Click, Some(0.0));
    let started = starts_and_stops(&mut show).len();
    assert!(started < spids.len(), "{started} of them play");
    assert_eq!(show.media_way_given(), Some(0));
    show.tick(&d, 1.0);
    assert_eq!(show.media_way_given(), None, "told once");
    show.input(&d, Input::Go(1), Some(1.0));
    show.input(&d, Input::Go(0), Some(1.0));
    show.input(&d, Input::Click, Some(1.0));
    assert_eq!(show.media_way_given(), Some(0), "the slide is shown again");
}
