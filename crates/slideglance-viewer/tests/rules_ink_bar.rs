//! The ink tools bar's rules in the show (viewer.md 「보기」 쇼 도구 막대와 잉크 도구 막대): its
//! tools in their order, the picker of colours, effects and widths and what each pick does to
//! the tool in use. The show is the frames' presentation on its third slide.

mod support;

use egui::{Rect, Role, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use slideglance_viewer::commands::Command;
use slideglance_viewer::commands::{ViewerCommand, ViewerCommands};
use slideglance_viewer::resources;
use slideglance_viewer::settings::InkColour;
use slideglance_viewer::settings::PenWidth;
use support::pointer::{drag, line};
use support::show::{FRAME_SCREEN, point, run, show, viewer};
use support::{Framed, KITTEST_MARGIN};
use typecore_app::dispatch::DispatchCore;
use typecore_app::opening::OpeningCore;
use typecore_l10n::{Language, Localizer};

fn name_of(command: Command) -> String {
    Localizer::new(Language::Korean, &resources())
        .text(command.spec().label)
        .as_str()
        .to_owned()
}

/// The show with the bars showing.
fn bars(name: &str) -> Harness<'static, Framed> {
    let mut h = show(name);
    point(&mut h, pos2(640.0, 360.0));
    h
}

/// The buttons of the ink bar, top to bottom: the bar is the vertical stack at the screen's
/// left edge, which holds the button named 「잉크 재생」.
fn ink_bar(h: &Harness<'static, Framed>) -> Vec<(String, Rect)> {
    let replay = h
        .get_by_label(&name_of(Command::Product(ViewerCommand::InkReplay)))
        .rect();
    let mut found: Vec<(String, Rect)> = h
        .query_all_by_role(Role::Button)
        .filter(|n| (n.rect().center().x - replay.center().x).abs() < 2.0)
        .map(|n| {
            (
                n.accesskit_node().label().unwrap_or_default().to_owned(),
                n.rect(),
            )
        })
        .collect();
    found.sort_by(|a, b| a.1.top().total_cmp(&b.1.top()));
    found
}

/// The toolbars on the screen as the screen reader finds them: each with the bar's name and
/// its place.
fn toolbars(h: &Harness<'static, Framed>) -> Vec<(String, Rect)> {
    h.query_all_by_role(Role::Toolbar)
        .map(|n| {
            (
                n.accesskit_node().label().unwrap_or_default().to_owned(),
                n.rect(),
            )
        })
        .collect()
}

/// The show's bars and the normal view's bars are toolbars named for the bar, and the button of
/// a tool stands inside the toolbar that holds it (viewer.md 「접근성」).
#[test]
fn the_bars_are_toolbars_named_for_the_bar() {
    let h = bars("rules-ink-bar-toolbar-show");
    let found = toolbars(&h);
    let ink = found
        .iter()
        .find(|(name, _)| *name == name_of(Command::Product(ViewerCommand::InkBar)))
        .expect("the ink bar is a toolbar of its name");
    assert!(
        found
            .iter()
            .any(|(name, _)| *name == name_of(Command::Product(ViewerCommand::ToolsBar)))
    );
    assert!(
        h.query_all_by_label(&name_of(Command::Product(ViewerCommand::Pen)))
            .any(|n| ink.1.contains_rect(n.rect())),
        "the pen button stands in the ink toolbar"
    );

    let (mut h, _, _) = support::draw::drawing("rules-ink-bar-toolbar-normal");
    if !viewer(&h).checked(Command::Product(ViewerCommand::ViewBar)) {
        support::draw::run(&mut h, Command::Product(ViewerCommand::ViewBar));
    }
    let found = toolbars(&h);
    let names: Vec<&str> = found.iter().map(|(name, _)| name.as_str()).collect();
    assert!(
        names.contains(&name_of(Command::Product(ViewerCommand::InkBar)).as_str()),
        "{names:?}"
    );
    assert!(
        names.contains(&name_of(Command::Product(ViewerCommand::ViewBar)).as_str()),
        "{names:?}"
    );
}

/// The ink bar holds its tools in the document's order in four groups, and a tool that is on
/// goes off when its button is pressed again.
#[test]
fn the_ink_bar_holds_its_tools_in_four_groups_and_a_pressed_tool_goes_off() {
    let mut h = bars("rules-ink-bar-set");
    let bar = ink_bar(&h);
    let grip = "막대 메뉴".to_owned();
    let expected = [
        grip,
        name_of(Command::Product(ViewerCommand::Pen)),
        name_of(Command::Product(ViewerCommand::Pencil)),
        name_of(Command::Product(ViewerCommand::Highlighter)),
        name_of(Command::Product(ViewerCommand::Eraser)),
        name_of(Command::Product(ViewerCommand::PartEraser)),
        name_of(Command::Product(ViewerCommand::SegmentEraser)),
        name_of(Command::Product(ViewerCommand::InkSelect)),
        "색과 굵기".to_owned(),
        name_of(Command::Product(ViewerCommand::StraightLine)),
        name_of(Command::Product(ViewerCommand::Ruler)),
        name_of(Command::Product(ViewerCommand::ShapeRecognition)),
        name_of(Command::Product(ViewerCommand::InkReplay)),
        name_of(Command::Product(ViewerCommand::UndoInk)),
        name_of(Command::Product(ViewerCommand::RedoInk)),
        name_of(Command::Product(ViewerCommand::ClearInk)),
    ];
    let names: Vec<&str> = bar.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        expected.iter().map(String::as_str).collect::<Vec<_>>()
    );
    // A group stands apart from the one before it by more than the gap inside a group.
    let gaps: Vec<f32> = bar
        .windows(2)
        .map(|w| w[1].1.top() - w[0].1.bottom())
        .collect();
    let apart: Vec<usize> = (0..gaps.len())
        .filter(|i| gaps[*i] > gaps[1] + 2.0)
        .collect();
    // Between the tools and the colour button, the colour button and the lines, the lines and
    // the replay group.
    assert_eq!(
        apart,
        vec![7, 8, 11],
        "the groups' breaks stand at {gaps:?}"
    );

    let pen = name_of(Command::Product(ViewerCommand::Pen));
    h.query_all_by_label(&pen)
        .next()
        .expect("the ink bar's pen")
        .click();
    h.run();
    assert!(
        viewer(&h).checked(Command::Product(ViewerCommand::Pen)),
        "the pen is on"
    );
    h.query_all_by_label(&pen)
        .next()
        .expect("the ink bar's pen")
        .click();
    h.run();
    assert!(
        !viewer(&h).checked(Command::Product(ViewerCommand::Pen)),
        "the pen went off"
    );
}

/// How many pixels of the show's slide area are within `tolerance` of `colour`.
fn pixels_of(
    h: &mut Harness<'static, Framed>,
    area: Rect,
    colour: [u8; 3],
    tolerance: u8,
) -> usize {
    let image = h.render().expect("the frame renders");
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

/// The slide the frames' show fits to the screen.
fn slide() -> Rect {
    let inside = Rect::from_min_size(
        pos2(KITTEST_MARGIN, KITTEST_MARGIN),
        vec2(
            FRAME_SCREEN.0 - 2.0 * KITTEST_MARGIN,
            FRAME_SCREEN.1 - 2.0 * KITTEST_MARGIN,
        ),
    );
    let height = (inside.width() * 9.0 / 16.0).min(inside.height());
    Rect::from_center_size(inside.center(), vec2(height * 16.0 / 9.0, height))
}

const RED: [u8; 3] = [0xD1, 0x34, 0x38];
const BLUE: [u8; 3] = [0x00, 0x63, 0xB1];

/// A stroke across the slide at the share `y` of its height.
fn stroke(h: &mut Harness<'static, Framed>, y: f32) {
    drag(h, &line(slide(), 0.2, 0.8, y));
}

/// The 「색과 굵기」 button draws the pen's colour as a dot of the pen's width; its picker holds
/// six colours, eight effects, three widths and three sizes of the part eraser.
#[test]
fn the_colour_button_draws_the_pens_dot_and_its_picker_holds_every_choice() {
    let mut h = bars("rules-ink-bar-picker");
    let at = |h: &Harness<'static, Framed>| h.get_by_label("색과 굵기").rect();
    let dot_in = |h: &mut Harness<'static, Framed>, colour: [u8; 3]| {
        let rect = at(h);
        pixels_of(h, rect, colour, 12)
    };
    assert!(dot_in(&mut h, RED) > 10, "the button draws the red dot");
    assert_eq!(dot_in(&mut h, BLUE), 0);
    let thin_red = dot_in(&mut h, RED);

    h.get_by_label("색과 굵기").click();
    h.run();
    let count = |h: &Harness<'static, Framed>, names: &[&str]| {
        names
            .iter()
            .filter(|n| {
                h.query_all_by_role(Role::RadioButton)
                    .any(|r| r.accesskit_node().label().as_deref() == Some(*n))
            })
            .count()
    };
    assert_eq!(
        count(&h, &["빨강", "파랑", "초록", "노랑", "검정", "흰색"]),
        6
    );
    assert_eq!(
        count(
            &h,
            &[
                "은하",
                "무지개",
                "금",
                "은",
                "용암",
                "바다",
                "로즈 골드",
                "브론즈"
            ]
        ),
        8
    );
    assert_eq!(count(&h, &["가늘게", "굵게"]), 2);
    assert_eq!(count(&h, &["작게", "크게"]), 2);
    let radios = h.query_all_by_role(Role::RadioButton).count();
    assert_eq!(
        radios,
        6 + 8 + 3 + 3,
        "no other choice stands in the picker"
    );

    // A colour and a width picked draw the new dot on the button.
    h.get_by_label("굵게").click();
    h.run();
    h.get_by_label("색과 굵기").click();
    h.run();
    h.get_by_label("파랑").click();
    h.run();
    assert_eq!(viewer(&h).settings().pen_width, PenWidth::Thick);
    let thick_blue = dot_in(&mut h, BLUE);
    assert_eq!(dot_in(&mut h, RED), 0, "the dot is no longer red");
    assert!(
        thick_blue > thin_red,
        "the thick dot ({thick_blue}) is bigger than the thin one ({thin_red})"
    );
}

/// A colour picked goes to the tool in use: the highlighter's own when it is on, else the pen's;
/// a width goes to both tools; an effect makes an effect pen, a colour picked on it gives the
/// plain pen back, and the pencil draws in the colour picked.
#[test]
fn a_picked_colour_and_width_go_to_the_tool_in_use() {
    // Highlighter on: its colour changes, the pen's stays.
    let mut h = bars("rules-ink-bar-highlighter");
    run(&mut h, Command::Product(ViewerCommand::Highlighter));
    h.get_by_label("색과 굵기").click();
    h.run();
    h.get_by_label("파랑").click();
    h.run();
    assert!(
        viewer(&h).checked(Command::Product(ViewerCommand::Highlighter)),
        "still the highlighter"
    );
    let s = viewer(&h).settings();
    assert_eq!(s.highlighter_colour, Some(InkColour::Blue));
    assert_eq!(s.pen_colour, InkColour::Red, "the pen's colour stayed");

    // An effect pen draws in its effect; a colour picked on it draws a plain pen in that colour.
    let mut h = bars("rules-ink-bar-effect");
    run(&mut h, Command::Product(ViewerCommand::Pen));
    h.get_by_label("색과 굵기").click();
    h.run();
    h.get_by_label("바다").click();
    h.run();
    let area = slide();
    let before = pixels_of(&mut h, area, RED, 12);
    stroke(&mut h, 0.3);
    assert_eq!(
        pixels_of(&mut h, area, RED, 12),
        before,
        "an effect pen draws no red"
    );
    h.get_by_label("색과 굵기").click();
    h.run();
    h.get_by_label("빨강").click();
    h.run();
    stroke(&mut h, 0.6);
    assert!(
        pixels_of(&mut h, area, RED, 12) > before + 100,
        "the colour picked gave the plain red pen back"
    );

    // The pencil stays the pencil and draws in the colour picked.
    let mut h = bars("rules-ink-bar-pencil");
    run(&mut h, Command::Product(ViewerCommand::Pencil));
    h.get_by_label("색과 굵기").click();
    h.run();
    h.get_by_label("파랑").click();
    h.run();
    assert!(
        viewer(&h).checked(Command::Product(ViewerCommand::Pencil)),
        "still the pencil"
    );
    assert!(!viewer(&h).checked(Command::Product(ViewerCommand::Pen)));
    stroke(&mut h, 0.4);
    let blue = pixels_of(&mut h, slide(), BLUE, 40);
    assert!(blue > 50, "the pencil drew {blue} blue pixels");
}

/// Whether the bar menu is open after a finger pressed a bar's grip with touch input and held
/// it for `steps` frames of a quarter second.
fn grip_menu_open_after(name: &str, steps: usize) -> bool {
    use egui::TouchPhase;
    use slideglance_viewer::View;
    use support::touch::{finger, tap};
    let dir = support::scratch(name);
    let mut viewer = support::viewer_in(&dir);
    viewer.set_touch_input(true);
    viewer.open_path(&support::frame_deck(&dir, "분기 보고"));
    support::opened(&mut viewer);
    viewer.set_view(View::Show);
    let size = (1194.0, 834.0);
    let mut h = support::framed_stepping(viewer, Language::Korean, size, 0.25);
    support::settle(&mut h, |s| &s.viewer);
    // A press in the band under the slide shows the bars.
    tap(&mut h, pos2(size.0 / 2.0, size.1 - 4.0));
    let top = "위쪽에 두기";
    let grip = h
        .query_all_by_label("막대 메뉴")
        .next()
        .expect("a grip")
        .rect()
        .center();
    assert!(h.query_all_by_label(top).next().is_none(), "no menu yet");
    finger(&mut h, grip, TouchPhase::Start);
    for _ in 0..steps {
        h.step();
    }
    finger(&mut h, grip, TouchPhase::End);
    h.run();
    h.query_all_by_label(top).next().is_some()
}

/// With touch input a press held on a bar's grip past the long press time, which is no click,
/// opens the bar menu.
#[test]
fn a_long_press_on_the_grip_opens_the_bar_menu_with_touch() {
    assert!(
        grip_menu_open_after("rules-ink-bar-touch-grip", 4),
        "a long press opens the bar menu"
    );
}

/// With touch input a short press on a bar's grip, which is a click, opens no menu.
#[test]
fn a_short_press_on_the_grip_opens_no_bar_menu_with_touch() {
    assert!(
        !grip_menu_open_after("rules-ink-bar-touch-grip-short", 1),
        "a tap opens no menu"
    );
}

/// The height of the button named `name` in the first of the nodes that have it.
fn button_height(h: &Harness<'static, Framed>, name: &str) -> f32 {
    h.query_all_by_label(name)
        .next()
        .unwrap_or_else(|| panic!("no button named {name}"))
        .rect()
        .height()
}

/// The setting 「도구 막대 크기」 sizes the show's two bars and the normal view's two bars alike:
/// each size gives one button height to all four, and the sizes grow from small to large.
#[test]
fn the_bar_size_setting_sizes_the_show_bars_and_the_normal_views_bars_alike() {
    use slideglance_viewer::View;
    use slideglance_viewer::settings::BarSize;
    let pen = name_of(Command::Product(ViewerCommand::Pen));
    let previous = name_of(Command::Product(ViewerCommand::PreviousSlide));
    let back = name_of(Command::Product(ViewerCommand::Previous));
    let mut heights = Vec::new();
    for size in BarSize::ALL {
        let (mut h, _, _) = support::draw::drawing(&format!("rules-ink-bar-size-{size:?}"));
        h.state_mut()
            .viewer
            .change_settings(|s| s.show_bars.size = Some(size));
        if !viewer(&h).checked(Command::Product(ViewerCommand::ViewBar)) {
            support::draw::run(&mut h, Command::Product(ViewerCommand::ViewBar));
        }
        h.run();
        let normal = (button_height(&h, &pen), button_height(&h, &previous));
        h.state_mut().viewer.go_to(2);
        h.state_mut().viewer.set_view(View::Show);
        support::settle(&mut h, |s| &s.viewer);
        point(&mut h, pos2(640.0, 360.0));
        let shown = (button_height(&h, &pen), button_height(&h, &back));
        assert_eq!(normal.0, normal.1, "{size:?}: the normal view's bars");
        assert_eq!(shown.0, shown.1, "{size:?}: the show's bars");
        assert_eq!(normal.0, shown.0, "{size:?}: the normal view and the show");
        heights.push(normal.0);
    }
    assert!(
        heights.windows(2).all(|w| w[0] < w[1]),
        "small, medium and large grow: {heights:?}"
    );
    // Not chosen, a pointer window takes the medium size.
    let (h, _, _) = support::draw::drawing("rules-ink-bar-size-default");
    assert_eq!(viewer(&h).settings().show_bars.size, None);
    assert_eq!(
        button_height(&h, &pen),
        heights[1],
        "the default is the medium size"
    );
}

/// The edge, pin, fold and closing of the two bars are kept in the settings file and stand the
/// same in a show of a viewer that starts afterwards.
#[test]
fn the_bars_places_are_kept_for_the_next_show() {
    let dir = support::scratch("rules-ink-bar-kept");
    let first = {
        let deck = support::frame_deck(&dir, "분기 보고");
        let mut v = support::viewer_in(&dir);
        v.open_path(&deck);
        support::opened(&mut v);
        let mut h = support::framed(v, Language::Korean, FRAME_SCREEN);
        support::settle(&mut h, |s| &s.viewer);
        h.state_mut().viewer.go_to(2);
        h.state_mut()
            .viewer
            .set_view(slideglance_viewer::View::Show);
        support::settle(&mut h, |s| &s.viewer);
        point(&mut h, pos2(640.0, 360.0));
        // The ink bar: to the top, pinned, then folded; the show tools bar: closed.
        for row in ["위쪽에 두기", "고정", "접기"] {
            h.query_all_by_label("막대 메뉴")
                .next()
                .expect("the ink bar's grip")
                .click();
            h.run();
            h.get_by_label(row).click();
            h.run();
        }
        h.query_all_by_label("막대 메뉴")
            .last()
            .expect("the show tools bar's grip")
            .click();
        h.run();
        h.get_by_label("닫기").click();
        h.run();
        let bars = viewer(&h).settings().show_bars;
        assert_eq!(bars.ink.edge, slideglance_viewer::settings::Edge::Top);
        assert!(bars.ink.pinned && bars.ink.folded && bars.ink.open);
        assert!(!bars.controls.open);
        bars
    };

    let deck = dir.join("분기 보고");
    let mut v = support::viewer_in(&dir);
    v.open_path(&deck);
    support::opened(&mut v);
    let mut h = support::framed(v, Language::Korean, FRAME_SCREEN);
    support::settle(&mut h, |s| &s.viewer);
    h.state_mut().viewer.go_to(2);
    h.state_mut()
        .viewer
        .set_view(slideglance_viewer::View::Show);
    support::settle(&mut h, |s| &s.viewer);
    let second = viewer(&h).settings().show_bars;
    assert_eq!(second.ink.edge, first.ink.edge);
    assert_eq!(
        (
            second.ink.pinned,
            second.ink.folded,
            second.ink.open,
            second.controls.open
        ),
        (true, true, true, false),
        "the next show's bars stand as they were left"
    );
    // The pinned, folded ink bar stands at the top with its grip alone; the closed bar is gone.
    let grips: Vec<Rect> = h
        .query_all_by_label("막대 메뉴")
        .map(|n| n.rect())
        .collect();
    assert_eq!(grips.len(), 1, "only the ink bar is open: {grips:?}");
    assert!(
        grips[0].top() < 100.0,
        "the ink bar stands at the top: {:?}",
        grips[0]
    );
    assert!(
        h.query_by_label(&name_of(Command::Product(ViewerCommand::Pen)))
            .is_none(),
        "folded to its grip"
    );
}
