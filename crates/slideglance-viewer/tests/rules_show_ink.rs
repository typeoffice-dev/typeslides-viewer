//! The show's pen and laser colours against the presentation's own show settings (viewer.md
//! 「보기」 펜과 레이저 포인터): the pen starts in the presentation's pen colour (`p:penClr`) and
//! in red without one, and the laser is drawn in the settings' colour whatever laser colour
//! (`p14:laserClr`) the presentation states.

mod support;

use egui::{Event, Rect, pos2, vec2};
use egui_kittest::Harness;
use slideglance_viewer::commands::Command;
use slideglance_viewer::commands::ViewerCommand;
use slideglance_viewer::dispatch::DispatchCore;
use slideglance_viewer::opening::OpeningCore;
use slideglance_viewer::settings::LaserColour;
use slideglance_viewer::{View, Viewer};
use support::link_deck::{exported, with_presentation_properties};
use support::pointer::{drag, line};
use support::{Framed, KITTEST_MARGIN, framed, scratch, settle, viewer_in};
use typecore_l10n::Language;

const SCREEN: (f32, f32) = (1280.0, 720.0);

/// The presentation's pen colour, a purple no setting offers.
const PURPLE: [u8; 3] = [0x70, 0x30, 0xA0];

const PEN_CLR: &str =
    r#"<p:showPr><p:sldAll/><p:penClr><a:srgbClr val="7030A0"/></p:penClr></p:showPr>"#;
const LASER_CLR: &str = r#"<p:showPr><p:sldAll/><p:extLst><p:ext uri="{2FDB2607-1784-4EEB-B798-7EB5836EED8A}"><p14:laserClr xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main"><a:srgbClr val="7030A0"/></p14:laserClr></p:ext></p:extLst></p:showPr>"#;

/// The show of the test deck as a PPTX file whose show properties are `show_pr`, the settings
/// changed by `settings`.
fn show_of(
    name: &str,
    show_pr: &str,
    settings: impl FnOnce(&mut slideglance_viewer::settings::Settings),
) -> Harness<'static, Framed> {
    let dir = scratch(name);
    let file = dir.join("deck.pptx");
    std::fs::write(&file, with_presentation_properties(exported(), show_pr)).unwrap();
    let mut viewer: Viewer = viewer_in(&dir);
    viewer.change_settings(settings);
    viewer.open_path(&file);
    support::opened(&mut viewer);
    viewer.go_to(0);
    viewer.set_view(View::Show);
    let mut h = framed(viewer, Language::Korean, SCREEN);
    settle(&mut h, |s| &s.viewer);
    h
}

/// The slide the show fits to the window inside kittest's margin.
fn slide() -> Rect {
    let inside = Rect::from_min_size(
        pos2(KITTEST_MARGIN, KITTEST_MARGIN),
        vec2(
            SCREEN.0 - 2.0 * KITTEST_MARGIN,
            SCREEN.1 - 2.0 * KITTEST_MARGIN,
        ),
    );
    let height = (inside.width() * 9.0 / 16.0).min(inside.height());
    Rect::from_center_size(inside.center(), vec2(height * 16.0 / 9.0, height))
}

/// How many pixels of the slide are within `tolerance` of `colour` in each channel.
fn pixels_of(h: &mut Harness<'static, Framed>, colour: [u8; 3], tolerance: u8) -> usize {
    let image = h.render().expect("the frame renders");
    let area = slide();
    let mut n = 0;
    for y in area.top() as u32..area.bottom() as u32 {
        for x in area.left() as u32..area.right() as u32 {
            let [r, g, b, _] = image.get_pixel(x, y).0;
            if [(r, colour[0]), (g, colour[1]), (b, colour[2])]
                .iter()
                .all(|(a, c)| a.abs_diff(*c) <= tolerance)
            {
                n += 1;
            }
        }
    }
    n
}

fn run(h: &mut Harness<'static, Framed>, command: Command) {
    let ctx = h.ctx.clone();
    assert!(h.state_mut().viewer.run(&ctx, command), "{command:?}");
    h.run_steps(4);
}

/// The pen's first colour is the presentation's pen colour when its show settings state one,
/// red (the settings' pen colour) when they do not.
#[test]
fn the_pen_starts_in_the_presentations_pen_colour_or_in_red() {
    let red = [0xD1, 0x34, 0x38];
    let mut with = show_of("rules-show-ink-penclr", PEN_CLR, |_| {});
    run(&mut with, Command::Product(ViewerCommand::Pen));
    drag(&mut with, &line(slide(), 0.2, 0.8, 0.5));
    let purple = pixels_of(&mut with, PURPLE, 12);
    assert!(purple > 100, "the stroke is {purple} purple pixels");
    assert_eq!(pixels_of(&mut with, red, 12), 0, "and no red");

    let mut without = show_of(
        "rules-show-ink-no-penclr",
        "<p:showPr><p:sldAll/></p:showPr>",
        |_| {},
    );
    run(&mut without, Command::Product(ViewerCommand::Pen));
    drag(&mut without, &line(slide(), 0.2, 0.8, 0.5));
    assert!(
        pixels_of(&mut without, red, 12) > 100,
        "red without a pen colour"
    );
    assert_eq!(pixels_of(&mut without, PURPLE, 12), 0);
}

/// The laser pointer's ring colours, red, green and blue, as the settings offer them.
const RINGS: [[u8; 3]; 3] = [[0xD1, 0x34, 0x38], [0x10, 0x7C, 0x10], [0x00, 0x63, 0xB1]];

/// The laser pointer's dot is the settings' colour; the presentation's laser colour is not used.
#[test]
fn the_laser_uses_the_settings_colour_and_not_the_presentations() {
    for (colour, chosen) in [
        (LaserColour::Red, 0usize),
        (LaserColour::Green, 1),
        (LaserColour::Blue, 2),
    ] {
        let mut h = show_of("rules-show-ink-laser", LASER_CLR, |s| {
            s.laser_colour = colour
        });
        run(&mut h, Command::Product(ViewerCommand::Laser));
        let at = slide().center();
        h.event(Event::PointerMoved(pos2(at.x - 3.0, at.y)));
        h.step();
        h.event(Event::PointerMoved(at));
        h.run_steps(4);
        let image = h.render().expect("the frame renders");
        let area = Rect::from_center_size(at, vec2(60.0, 60.0));
        let count = |colour: [u8; 3]| {
            let mut n = 0;
            for y in area.top() as u32..area.bottom() as u32 {
                for x in area.left() as u32..area.right() as u32 {
                    let px = image.get_pixel(x, y).0;
                    n += usize::from((0..3).all(|i| px[i].abs_diff(colour[i]) <= 30));
                }
            }
            n
        };
        assert!(
            count(RINGS[chosen]) > 5,
            "{colour:?}: the ring is the settings' colour"
        );
        for other in (0..3).filter(|i| *i != chosen) {
            assert_eq!(
                count(RINGS[other]),
                0,
                "{colour:?}: no ring of the colour {other}"
            );
        }
        assert_eq!(
            count(PURPLE),
            0,
            "{colour:?}: the presentation's laser colour is not used"
        );
    }
}
