//! The tokens of the presentation's own parts, held to viewer.md's 「치수」 and 「색」 tables and
//! to the mockup as the look's are: the slide show, the presenter view, the slide previews, the
//! animation timeline and pane, and the window's slide list, notes pane and animation pane.
#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "the token module writes the values the widgets draw with, as typecore-look's does"
)]

/// The window's panes of a presentation (viewer.md 「치수」 창, 「창 구성」).
pub mod window {
    /// The slide list's width (viewer.md 「치수」 창 · 슬라이드 목록).
    pub const SLIDE_LIST_WIDTH: f32 = 252.0;
    /// The animation pane's width (viewer.md 「창 구성」 애니메이션 창).
    pub const ANIMATIONS_WIDTH: f32 = 300.0;
    /// The speaker notes pane's height before it is dragged (viewer.md 「치수」 창 · 발표자 노트 창,
    /// 923~972).
    pub const NOTES_HEIGHT: f32 = 49.0;
    /// The least and the most height a drag gives the notes pane.
    pub const NOTES_MIN: f32 = 40.0;
    pub const NOTES_MAX: f32 = 480.0;
    /// The space between the notes pane's edges and its text (mockup `.notes` padding 10 12).
    pub const NOTES_INSET: f32 = 10.0;
    /// The speaker notes pane's text size (viewer.md 「치수」 창: 노트 13).
    pub const NOTES_TEXT: f32 = 13.0;
}

/// The dialog 「인쇄」.
pub mod print {
    /// The labels' column, the gap between it and the values, and the gap between two rows (mockup
    /// `.vw-dlgf`). A value takes what the labels leave of the dialog's body.
    pub const LABEL_WIDTH: f32 = 90.0;
    pub const COLUMN_GAP: f32 = 10.0;
    pub const ROW_GAP: f32 = 8.0;
    /// The text size of the sentence under the check boxes (mockup `.dlg .hint`).
    pub const NOTE_TEXT: f32 = 11.5;
}

/// Touch input on the presentation's parts (viewer.md 「터치 치수」, 「터치 제스처」).
pub mod touch {
    use egui::Vec2;

    /// In the show, two fingers drawn together to 70 % of their distance open the all-slides
    /// grid, and spread to 140 % zoom the slide.
    pub const PINCH_GRID: f32 = 0.7;
    pub const SPREAD_ZOOM: f32 = 1.4;
    /// The slide strip under the slide in portrait and the narrow class: its height, its
    /// previews' size, the space between them and its insets.
    pub const STRIP: f32 = 132.0;
    pub const STRIP_PREVIEW: Vec2 = Vec2::new(160.0, 90.0);
    pub const STRIP_GAP: f32 = 12.0;
    pub const STRIP_INSET: Vec2 = Vec2::new(12.0, 10.0);
}

/// The slide show, the reading view and the presenter view (viewer.md 「치수」 발표자 보기,
/// 슬라이드 쇼 and 읽기용 보기).
pub mod show {
    use egui::{Color32, Vec2};

    /// The show's end screen text: 28 points, 64 points from the top (viewer.md 「치수」 슬라이드
    /// 쇼 · 끝 화면 문구).
    pub const END_TEXT: f32 = 28.0;
    pub const END_TOP: f32 = 64.0;
    /// On a touch screen: 18 points, 40 from the top (mockup `.vk-full .vw-endtxt`).
    pub const TOUCH_END_TEXT: f32 = 18.0;
    pub const TOUCH_END_TOP: f32 = 40.0;
    /// The presenter view's elapsed time: 28 points in `#999999` (viewer.md 「치수」 발표자 보기 ·
    /// 경과 시간).
    pub const CLOCK_TEXT: f32 = 28.0;
    pub const CLOCK: Color32 = Color32::from_rgb(0x99, 0x99, 0x99);
    /// The show tools bar (viewer.md 「치수」 슬라이드 쇼 · 쇼 도구 막대): 26 points from the
    /// screen's left and 30 from its bottom, 8 points inside, buttons 44 by 44 points 4 apart,
    /// corners 14, `#191919` at 78 % with a border of white at 12 % (premultiplied). It shows for
    /// 3 seconds after the pointer moves or a touch presses (viewer.md 「터치」 쇼 도구).
    pub const TOOLS_LEFT: f32 = 26.0;
    pub const TOOLS_BOTTOM: f32 = 30.0;
    pub const TOOLS_PADDING: f32 = 8.0;
    pub const TOOLS_BUTTON: f32 = 44.0;
    pub const TOOLS_GAP: f32 = 4.0;
    pub const TOOLS_RADIUS: u8 = 14;
    pub const TOOLS_FILL: Color32 = Color32::from_rgba_premultiplied(20, 20, 20, 199);
    pub const TOOLS_BORDER: Color32 = Color32::from_rgba_premultiplied(31, 31, 31, 31);
    pub const TOOLS_SHOWN: f64 = 3.0;
    /// A tools bar button's hover is rounded 8 (mockup `.vw-ctl span`); a named button (「쇼
    /// 마침」) puts its name ([`typecore_look::tokens::dark::TOOLS_TEXT`] points, [`typecore_look::tokens::dark::TOOLS_INK`]) 8
    /// points after its icon, 10 points inside its left end and 14 inside its right (mockup
    /// `.vw-ctl span.vk-lab`).
    pub const TOOLS_HOVER_RADIUS: u8 = 8;
    pub const TOOLS_LABEL_GAP: f32 = 8.0;
    pub const TOOLS_LABEL_LEFT: f32 = 10.0;
    pub const TOOLS_LABEL_RIGHT: f32 = 14.0;
    /// With touch input the bar stands 16 points from the screen's left, in the black band
    /// below the slide when the band holds it with 20 points below it, else over the slide's
    /// lower left (viewer.md 「터치」 쇼 도구, mockup `vkCtl`).
    pub const TOOLS_TOUCH_LEFT: f32 = 16.0;
    pub const TOOLS_TOUCH_BELOW: f32 = 20.0;
    /// The presenter view's 「다음 슬라이드」: 24 points (viewer.md 「치수」 발표자 보기).
    pub const HEADING_TEXT: f32 = 24.0;
    /// The presenter view's notes: 22 points in `#A8A8A8` (viewer.md 「치수」 발표자 보기 · 발표자
    /// 노트).
    pub const NOTES_TEXT: f32 = 22.0;
    pub const NOTES: Color32 = Color32::from_rgb(0xA8, 0xA8, 0xA8);
    /// The pen's six ink colours, red first (viewer.md 「보기」 펜): `#D13438`, `#0063B1`,
    /// `#107C10`, `#FFB900`, `#000000`, `#FFFFFF`.
    pub const INK_COLORS: [Color32; 6] = [
        Color32::from_rgb(0xD1, 0x34, 0x38),
        Color32::from_rgb(0x00, 0x63, 0xB1),
        Color32::from_rgb(0x10, 0x7C, 0x10),
        Color32::from_rgb(0xFF, 0xB9, 0x00),
        Color32::from_rgb(0x00, 0x00, 0x00),
        Color32::from_rgb(0xFF, 0xFF, 0xFF),
    ];
    /// The laser pointer's three colours, red first (viewer.md 「설정」 레이저 포인터 색).
    pub const LASER_COLORS: [Color32; 3] = [
        Color32::from_rgb(0xD1, 0x34, 0x38),
        Color32::from_rgb(0x10, 0x7C, 0x10),
        Color32::from_rgb(0x00, 0x63, 0xB1),
    ];
    /// The pen's stroke, in slide heights: 4.2 points on a slide 1152 points high, with round
    /// ends (PowerPoint 16.114, measured on a slowly drawn stroke).
    pub const PEN_WIDTH: f32 = 4.2 / 1152.0;
    /// The highlighter: `#FFFF00` at 50 % (premultiplied), its flat nib 5 wide and 21.5 high on
    /// a slide 1152 points high, in slide heights (PowerPoint 16.114, measured).
    pub const HIGHLIGHTER: Color32 = Color32::from_rgba_premultiplied(128, 128, 0, 128);
    pub const HIGHLIGHTER_NIB: Vec2 = Vec2::new(5.0 / 1152.0, 21.5 / 1152.0);
    /// The effect pens' swatches, in the order the picker shows them (galaxy, rainbow, gold,
    /// silver, lava, ocean, rose gold, bronze): each pen's strokes are drawn and kept in its
    /// colour, as PowerPoint 16.114 for Mac draws an effect pen's strokes as plain strokes in
    /// the brush's colour (`testing/powerpoint-probes/ink-brushes`).
    pub const EFFECT_COLORS: [Color32; 8] = [
        Color32::from_rgb(0x5C, 0x2D, 0x91),
        Color32::from_rgb(0xE8, 0x11, 0x23),
        Color32::from_rgb(0xC1, 0x9C, 0x00),
        Color32::from_rgb(0xA0, 0xA0, 0xA0),
        Color32::from_rgb(0xD8, 0x3B, 0x01),
        Color32::from_rgb(0x00, 0x78, 0xD4),
        Color32::from_rgb(0xE8, 0xA3, 0x9B),
        Color32::from_rgb(0xA0, 0x52, 0x2D),
    ];
    /// The pencil's share of a plain stroke's coverage, drawn as its alpha: PowerPoint 16.114's
    /// pencil texture summed 0.279 of the plain stroke's alpha (the renderer's rule too).
    pub const PENCIL_COVERAGE: f32 = 0.279;
    /// The highlighter's opacity, whatever its colour.
    pub const HIGHLIGHTER_OPACITY: f32 = 0.5;
    /// How many times its brush the renderer draws a pen stroke kept at a mouse's pressure:
    /// `0.25 + 1.5 × 24575 / 32767` (PowerPoint 16.114, `testing/powerpoint-probes/ink-brushes`).
    pub const MOUSE_TIP_SCALE: f32 = 0.25 + 1.5 * (24_575.0 / 32_767.0);
    /// How far from a stroke the eraser's press reaches, in screen points: the part eraser's
    /// middle size (viewer.md 「치수」 부분 지우개).
    pub const ERASER_REACH: f32 = 6.0;
    /// The part eraser's three reaches, small, middle and large, in screen points.
    pub const ERASER_REACHES: [f32; 3] = [4.0, 6.0, 18.0];
    /// The picker's part eraser sizes, rings as wide as each reach twice over, in points
    /// (viewer.md 「치수」 「색과 굵기」 고르기 판).
    pub const ERASER_RINGS: [f32; 3] = [8.0, 12.0, 36.0];
    /// The show's toolbars at each size, small, medium and large (viewer.md 「치수」 도구 막대 크기):
    /// the buttons' side, the padding and the gap between buttons, in points; the icons are
    /// `IconSize::S18`, `S20` and `S28`. Large is PowerPoint's own show controls'.
    pub const BAR_BUTTONS: [f32; 3] = [32.0, 38.0, 44.0];
    pub const BAR_PADDING: [f32; 3] = [4.0, 6.0, 8.0];
    pub const BAR_GAP: [f32; 3] = [2.0, 3.0, 4.0];
    /// How far a toolbar stands from the screen edge it is placed along (inside the safe area),
    /// in points: toward the edge, out of the slide's way.
    pub const BAR_MARGIN: f32 = 8.0;
    /// The grip's dots: white at 60 % (viewer.md 「치수」 막대의 손잡이).
    pub const TOOLS_GRIP: Color32 = Color32::from_rgba_premultiplied(153, 153, 153, 153);
    /// The rule between the ink tools bar's groups: white at 24 %.
    pub const TOOLS_RULE: Color32 = Color32::from_rgba_premultiplied(61, 61, 61, 61);
    /// The ring around a white dot on the 「색과 굵기」 button: `#8A8A8A`.
    pub const INK_DOT_RING: Color32 = Color32::from_rgb(0x8A, 0x8A, 0x8A);
    /// The lasso's dashed line and the selection handles' edge, in points (viewer.md 「치수」
    /// 올가미, 크기 조절 핸들).
    pub const LASSO_LINE: f32 = 1.5;
    pub const LASSO_DASH: f32 = 4.0;
    pub const INK_HANDLE: f32 = 8.0;
    /// The selection-colour outline around a picked stroke's box, in points (viewer.md
    /// 「치수」 고른 잉크).
    pub const INK_PICK: f32 = 2.0;
    /// The ruler lying on the slide (viewer.md 「치수」 자): its length and thickness in slide
    /// heights, the marks' lengths (a millimetre's, five's and a
    /// centimetre's) and the numbers' and the angle's sizes as shares of the thickness, how far
    /// outside an edge a stroke starts to follow it (slide heights) and how near a multiple of
    /// 15° the magnet draws it (degrees).
    pub const RULER_LENGTH: f32 = 1.0;
    pub const RULER_THICKNESS: f32 = 0.09;
    pub const RULER_MARKS: [f32; 3] = [0.12, 0.20, 0.32];
    pub const RULER_NUMBER: f32 = 0.24;
    pub const RULER_ANGLE: f32 = 0.30;
    pub const RULER_REACH: f32 = 0.02;
    pub const RULER_MAGNET: f32 = 2.0;
    /// The ruler's body: `#EEF2F6` at 80 %; its edge, marks, numbers and angle: `#3B4652`.
    pub const RULER_BODY: Color32 = Color32::from_rgb(0xEE, 0xF2, 0xF6);
    pub const RULER_BODY_OPACITY: f32 = 0.8;
    pub const RULER_INK: Color32 = Color32::from_rgb(0x3B, 0x46, 0x52);
    /// The dots of the pen menu's widths row, thinnest first, in points: as wide as each width
    /// draws on a slide 1152 points high, twice over (viewer.md 「치수」 펜 메뉴의 펜 굵기).
    pub const PEN_WIDTHS: [f32; 3] = [4.2, 8.4, 16.8];
    /// The laser pointer: a ring 8 points across in its colour, filled with the colour mixed
    /// 59 % toward white, in a glow reaching 12 points from its centre (PowerPoint 16.114,
    /// measured: a red ring around `#FF9696`).
    pub const LASER_DIAMETER: f32 = 8.0;
    /// The colour a deck's show settings give the pen, `#RRGGBB`: the slide's content, not a
    /// colour of the UI.
    #[must_use]
    pub const fn deck_ink(r: u8, g: u8, b: u8) -> Color32 {
        Color32::from_rgb(r, g, b)
    }
    /// The laser pointer's core: `ring` mixed [`LASER_CORE_WHITE`] toward white.
    #[must_use]
    pub fn laser_core(ring: Color32) -> Color32 {
        let mix = |c: u8| {
            let c = f32::from(c);
            (c + (255.0 - c) * LASER_CORE_WHITE).round() as u8
        };
        Color32::from_rgb(mix(ring.r()), mix(ring.g()), mix(ring.b()))
    }
    pub const LASER_RING: f32 = 1.5;
    pub const LASER_CORE_WHITE: f32 = 0.59;
    pub const LASER_GLOW: f32 = 12.0;
    /// Slide zoom magnifies the slide 2 times; an arrow moves it a tenth of the screen's width
    /// (PowerPoint 16.114, measured).
    pub const SLIDE_ZOOM: f32 = 2.0;
    pub const ZOOM_ARROW_STEP: f32 = 0.1;
    /// The media controls under a playing video or sound on the show's slide (viewer.md 「치수」
    /// 슬라이드 쇼 · 미디어 컨트롤): 36 high, at least 280 wide, 4 inside, the media's width,
    /// below its place when the screen holds it there, else above it, else over its lower edge; the
    /// tools bar's fill and border, corners 6; buttons 28 square with 20 point icons; the
    /// progress track 4 high in white at 30 % (premultiplied), the part played in white, each
    /// bookmark a dot 6 across in `#FFC83D`; the time 12 points in white, 8 from the track.
    pub const MEDIA_BAR_HEIGHT: f32 = 36.0;
    pub const MEDIA_BAR_MIN_WIDTH: f32 = 280.0;
    pub const MEDIA_BAR_PADDING: f32 = 4.0;
    pub const MEDIA_BAR_RADIUS: u8 = 6;
    pub const MEDIA_BUTTON: f32 = 28.0;
    pub const MEDIA_TRACK_HEIGHT: f32 = 4.0;
    pub const MEDIA_TRACK: Color32 = Color32::from_rgba_premultiplied(77, 77, 77, 77);
    pub const MEDIA_PLAYED: Color32 = Color32::WHITE;
    pub const MEDIA_BOOKMARK: Color32 = Color32::from_rgb(0xFF, 0xC8, 0x3D);
    pub const MEDIA_BOOKMARK_DIAMETER: f32 = 6.0;
    pub const MEDIA_TIME_TEXT: f32 = 12.0;
    pub const MEDIA_TIME_GAP: f32 = 8.0;
    /// How far the controls' 「뒤로」 and 「앞으로」 move the media, in ms; how far the commands
    /// 「미디어 앞으로 이동」 and 「미디어 뒤로 이동」 move it; how much 「미디어 음량 크게」 and
    /// 「미디어 음량 작게」 change its volume.
    pub const MEDIA_STEP_MS: f64 = 250.0;
    pub const MEDIA_SEEK_MS: f64 = 250.0;
    pub const MEDIA_VOLUME_STEP: f64 = 0.1;
    /// The mark on a medium that waits for a person's press (viewer.md 「치수」 슬라이드 쇼 ·
    /// 온라인 미디어 표시): a disc 56 across in the middle of the medium, of its shorter side where
    /// that is less and at least 28, in the tools bar's fill and border, the play mark half as wide.
    pub const MEDIA_MARK: f32 = 56.0;
    pub const MEDIA_MARK_MIN: f32 = 28.0;
    /// The outline around a shape held pressed whose hyperlink highlights its click
    /// (`highlightClick`, viewer.md 「치수」 슬라이드 쇼 · 클릭 강조): the shape's bounding box, a line
    /// 1 point wide on its edge in dashes 4 points long, `#CC01CC` and `#32FF33` in turn from each
    /// edge's left or top end (PowerPoint 16.114, measured).
    pub const CLICK_HIGHLIGHT_WIDTH: f32 = 1.0;
    pub const CLICK_HIGHLIGHT_DASH: f32 = 4.0;
    pub const CLICK_HIGHLIGHT_COLORS: [Color32; 2] = [
        Color32::from_rgb(0xCC, 0x01, 0xCC),
        Color32::from_rgb(0x32, 0xFF, 0x33),
    ];
    /// The caption over a playing video's lower edge (viewer.md 「치수」 슬라이드 쇼 · 자막):
    /// white text of a twentieth of the video's height, at least 12 points, on black at 75 %
    /// (premultiplied), 6 inside and 8 above the video's lower edge.
    pub const CAPTION_SHARE: f32 = 1.0 / 20.0;
    pub const CAPTION_MIN_TEXT: f32 = 12.0;
    pub const CAPTION_FILL: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 191);
    pub const CAPTION_PADDING: f32 = 6.0;
    pub const CAPTION_BOTTOM: f32 = 8.0;
    /// The white screen (viewer.md 「치수」 검은 화면 · 흰 화면).
    pub const WHITE: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
    /// The all-slides grid on a 2560 point wide screen, scaled to the screen's width (viewer.md
    /// 「치수」 슬라이드 쇼 · 모든 슬라이드): `#191919` behind, 112 points above and 160 at the
    /// sides, previews 520 by 292.5 four to a row, 40 apart across and 56 down, the heading 24
    /// points and the numbers 18 in `#A3A3A3`, the current slide's border `#DA6A53` 4 wide, a
    /// hidden slide's preview at 40 %.
    pub const GRID_SCREEN: f32 = 2560.0;
    pub const GRID_TOP: f32 = 112.0;
    pub const GRID_SIDE: f32 = 160.0;
    pub const GRID_TILE: Vec2 = Vec2::new(520.0, 292.5);
    pub const GRID_COLUMNS: usize = 4;
    pub const GRID_GAP_X: f32 = 40.0;
    pub const GRID_GAP_Y: f32 = 56.0;
    pub const GRID_HEADING: f32 = 24.0;
    pub const GRID_NUMBER: f32 = 18.0;
    pub const GRID_CURRENT: Color32 = Color32::from_rgb(0xDA, 0x6A, 0x53);
    pub const GRID_CURRENT_WIDTH: f32 = 4.0;
    pub const GRID_HIDDEN_OPACITY: f32 = 0.4;
    /// The grid's heading stands 32 points above the first row, a slide's number 10 below its
    /// preview (mockup `.vw-jump`).
    pub const GRID_HEADING_GAP: f32 = 32.0;
    pub const GRID_NUMBER_GAP: f32 = 10.0;
    /// The pen menu's colours: swatches 18 across, 8 apart, edged `#555555`, the chosen one
    /// ringed 2 wide in `#E0E0E0` 2 outside it (mockup `.vw-colors`).
    pub const SWATCH: f32 = 18.0;
    /// A swatch at the touch sizes.
    pub const TOUCH_SWATCH: f32 = 28.0;
    pub const SWATCH_GAP: f32 = 8.0;
    /// The gap between swatches at the touch sizes, and between the row's name and its first
    /// swatch (mockup `.vk-full .vk-menu .vw-colors`, `.popmenu div` gap).
    pub const TOUCH_SWATCH_GAP: f32 = 6.0;
    pub const TOUCH_SWATCH_LEAD: f32 = 24.0;
    pub const SWATCH_EDGE: Color32 = Color32::from_rgb(0x55, 0x55, 0x55);
    pub const SWATCH_CHOSEN: Color32 = Color32::from_rgb(0xE0, 0xE0, 0xE0);
}

/// The presenter view's places (viewer.md 「치수」 발표자 보기), in points of the 2560 × 1440
/// display they were read on, each a left, top, width and height or the edge named. On another
/// screen a place scales by the screen's width and height over these, and a size (text, icons,
/// borders) by the smaller of the two ([`crate::widgets::PresenterLayout`]).
pub mod presenter {
    use egui::Color32;

    /// The display the places were read on.
    pub const WIDTH: f32 = 2560.0;
    pub const HEIGHT: f32 = 1440.0;
    /// The top tools: from 18 at the left and 14 at the top, each an icon of 20 over its name
    /// of 12, 6 apart, the tools 14 apart (the icons' centres stand 41 apart; mockup
    /// `.vw-tbar`), in `#B5B5B5`.
    pub const TOP_LEFT: f32 = 18.0;
    pub const TOP_TOP: f32 = 14.0;
    pub const TOP_ICON: f32 = 20.0;
    pub const TOP_TEXT: f32 = 12.0;
    pub const TOP_NAME_GAP: f32 = 6.0;
    pub const TOP_GAP: f32 = 14.0;
    pub const TOOL: Color32 = Color32::from_rgb(0xB5, 0xB5, 0xB5);
    /// The elapsed time and its pause and restart buttons: the text box from 25 at the left
    /// and 72 at the top, the icons of 20 18 apart (mockup `.vw-timer`); 「일시 중지됨」 in 18
    /// `#DA6A53` after them.
    pub const TIMER_LEFT: f32 = 25.0;
    pub const TIMER_TOP: f32 = 72.0;
    pub const TIMER_ICON: f32 = 20.0;
    pub const TIMER_GAP: f32 = 18.0;
    pub const PAUSED_TEXT: f32 = 18.0;
    pub const PAUSED: Color32 = Color32::from_rgb(0xDA, 0x6A, 0x53);
    /// The time of day: its right end at 1531.5 (the slide shown ends at 1537), its text box at
    /// 72 like the elapsed time's, 28 points in `#A3A3A3`.
    pub const CLOCK_RIGHT: f32 = 1531.5;
    /// The slide shown.
    pub const CURRENT: [f32; 4] = [24.0, 112.0, 1513.0, 851.0];
    /// The bottom tools: from 26 at the left and 978 at the top, each 30 × 35 around its icon
    /// of 28, 8 apart (the icons' tops at 982.5; mockup `.vw-tools`), in `#A3A3A3`, `#303030`
    /// under the pointer and while its menu is open.
    pub const TOOLS_LEFT: f32 = 26.0;
    pub const TOOLS_TOP: f32 = 978.0;
    pub const TOOLS_SIZE: [f32; 2] = [30.0, 35.0];
    pub const TOOLS_ICON: f32 = 28.0;
    pub const TOOLS_GAP: f32 = 8.0;
    pub const TOOLS_HOVER: Color32 = Color32::from_rgb(0x30, 0x30, 0x30);
    pub const TOOLS_RADIUS: u8 = 6;
    /// 「이전」: 19 × 34 at 681, 979.5, `#4A4A4A` on the first slide; 「다음」 as far right of the
    /// progress bar as 「이전」 stands left of 「슬라이드 n/N」 (mockup `.vw-nav`, gap 22).
    pub const PREVIOUS: [f32; 4] = [681.0, 979.5, 19.0, 34.0];
    pub const NAV_GAP: f32 = 22.0;
    pub const NAV_OFF: Color32 = Color32::from_rgb(0x4A, 0x4A, 0x4A);
    /// 「슬라이드 n/N」: from 723.5 at the left, the text box at 976, 18 points in `#999999`.
    pub const POSITION_LEFT: f32 = 723.5;
    pub const POSITION_TOP: f32 = 976.0;
    pub const POSITION_TEXT: f32 = 18.0;
    /// The progress bar under it: 110 × 7.5 at 723, 1006, its ends round, on `#2B2B2B` filled
    /// `#DA6A53` by the share of the show's slides reached.
    pub const PROGRESS: [f32; 4] = [723.0, 1006.0, 110.0, 7.5];
    pub const PROGRESS_TRACK: Color32 = Color32::from_rgb(0x2B, 0x2B, 0x2B);
    pub const PROGRESS_FILL: Color32 = Color32::from_rgb(0xDA, 0x6A, 0x53);
    /// The line left of the right column: at 1561 from 60 down, 1 wide.
    pub const COLUMN_LINE: [f32; 2] = [1561.0, 60.0];
    /// 「다음 슬라이드」: from 1573.5 at the left, the text box at 72.
    pub const NEXT_HEADING: [f32; 2] = [1573.5, 72.0];
    /// The slide shown next, and the end of the show in its place: black, 「슬라이드 쇼 끝」
    /// centred in 22.
    pub const NEXT: [f32; 4] = [1776.0, 112.0, 571.0, 321.0];
    pub const NEXT_END_TEXT: f32 = 22.0;
    /// The line over the notes: at 443 from 1562 to the right edge.
    pub const NOTES_LINE: [f32; 2] = [1562.0, 443.0];
    /// The notes: from 1593 at the left and 454 at the top to 32 from the right edge and 1230,
    /// 22 points with lines 1.5 apart in `#A8A8A8`, 「이 슬라이드에는 발표자 노트가 없습니다.」 in
    /// `#6B6B6B`. 「노트 글자 크게」 and 「노트 글자 작게」 step the size by [`NOTES_STEP`] between
    /// [`NOTES_LEAST`] and [`NOTES_MOST`].
    pub const NOTES: [f32; 2] = [1593.0, 454.0];
    pub const NOTES_RIGHT: f32 = 32.0;
    pub const NOTES_BOTTOM: f32 = 1230.0;
    pub const NOTES_LINE_HEIGHT: f32 = 1.5;
    pub const NO_NOTES: Color32 = Color32::from_rgb(0x6B, 0x6B, 0x6B);
    pub const NOTES_STEP: f32 = 4.0;
    pub const NOTES_LEAST: f32 = 10.0;
    pub const NOTES_MOST: f32 = 58.0;
    /// 「노트 글자 크게」 and 「노트 글자 작게」: icons of 20 from 1577 at the left and 1250 at the
    /// top, 15 apart.
    pub const NOTES_SIZE: [f32; 2] = [1577.0, 1250.0];
    pub const NOTES_SIZE_ICON: f32 = 20.0;
    pub const NOTES_SIZE_GAP: f32 = 15.0;
    /// The slide strip at the bottom: from 1286, previews 208 × 117 (their 1 point border in
    /// `#D0D0D0` inside) from 3 at the left, 224 apart; the slide shown in a `#DA6A53` border
    /// of 3 outside, a hidden slide at 40 % with its number struck; the number 4 below in 11
    /// `#A3A3A3`.
    pub const STRIP_TOP: f32 = 1286.0;
    pub const STRIP_LEFT: f32 = 3.0;
    pub const STRIP_TILE: [f32; 2] = [208.0, 117.0];
    pub const STRIP_STEP: f32 = 224.0;
    pub const STRIP_BORDER: Color32 = Color32::from_rgb(0xD0, 0xD0, 0xD0);
    pub const STRIP_CURRENT: Color32 = Color32::from_rgb(0xDA, 0x6A, 0x53);
    pub const STRIP_CURRENT_WIDTH: f32 = 3.0;
    pub const STRIP_HIDDEN_OPACITY: f32 = 0.4;
    pub const STRIP_NUMBER_GAP: f32 = 4.0;
    pub const STRIP_NUMBER_TEXT: f32 = 11.0;
}

/// Slide previews in the slide list and the slide sorter (viewer.md 「창 구성」, 「치수」 여러
/// 슬라이드).
pub mod slides {
    use egui::{Color32, Shadow, Vec2};

    /// The shadow a slide casts on its workspace in the normal view: 0 1 4 at 25 % black
    /// (mockup `.vw-host`).
    pub const SLIDE_SHADOW: Shadow = Shadow {
        offset: [0, 1],
        blur: 4,
        spread: 0,
        color: Color32::from_black_alpha(64),
    };

    /// The accent border outside the chosen preview, 3 points (viewer.md 「치수」 여러 슬라이드
    /// · 미리 보기).
    pub const CHOSEN_WIDTH: f32 = 3.0;
    /// The space a slide fitted to the normal view's slide area (「창에 맞춤」) leaves on every
    /// side of it (viewer.md 「치수」 창 · 슬라이드 영역).
    pub const FIT_MARGIN: f32 = 28.0;
    /// How opaque a hidden slide's preview is drawn (viewer.md 「창 구성」: 45 %).
    pub const HIDDEN_OPACITY: f32 = 0.45;
    /// How opaque the preview of a slide the app has drawn faint is (viewer.md 「치수」 창 ·
    /// 슬라이드 목록에서 흐리게 그리는 슬라이드: 35 %).
    pub const FAINT_OPACITY: f32 = 0.35;
    /// How opaque the plate under a hidden slide's eye mark is (viewer.md 「색」 숨긴 슬라이드
    /// 표시: 90 %).
    pub const HIDDEN_PLATE_OPACITY: f32 = 0.9;
    /// A colour dot at a preview's lower right (viewer.md 「치수」 창 · 슬라이드 목록 색 점): its
    /// diameter with the white ring in it, how wide the ring is, the space to the preview's
    /// right and lower edges and between two dots, and the line round each.
    pub const DOT_SIDE: f32 = 10.0;
    pub const DOT_RING: f32 = 1.5;
    pub const DOT_INSET: f32 = 5.0;
    pub const DOT_GAP: f32 = 3.0;
    pub const DOT_EDGE: Color32 = Color32::from_black_alpha(51);
    /// A slide number's text size under a preview (viewer.md 「치수」 여러 슬라이드 · 번호).
    pub const NUMBER_TEXT: f32 = 13.0;
    /// Where the middle of the star of a slide with a transition or effects stands from its slide
    /// list preview's left top corner, under the number (viewer.md 「치수」 창 · 슬라이드 목록
    /// 움직임 표시).
    pub const MOTION_MARK: Vec2 = Vec2::new(-19.5, 31.0);
    /// The space between that star and the time beside it in the sorter (viewer.md 「치수」 여러
    /// 슬라이드 · 움직임 표시).
    pub const MOTION_GAP: f32 = 9.0;
    /// The space between a preview and its number below it (viewer.md 「치수」 여러 슬라이드 ·
    /// 번호: 미리 보기 아래 12).
    pub const NUMBER_GAP: f32 = 12.0;
    /// Where the sorter's first row stands: 40 from the workspace's top (viewer.md 「치수」 여러
    /// 슬라이드 · 미리 보기).
    pub const SORTER_TOP: f32 = 40.0;
    /// Where the slide list's first preview stands: 41 from the list's top with a section header
    /// above it (viewer.md 「치수」 슬라이드 목록 · 첫 미리 보기).
    pub const LIST_FIRST: f32 = 41.0;
    /// The space between a section header and the first preview under it in the slide list: the
    /// first preview's 41 less the header's 6 above and its own height.
    pub const LIST_HEADER_GAP: f32 = LIST_FIRST
        - typecore_look::tokens::list::SECTION_INSET
        - typecore_look::tokens::list::SECTION_HEIGHT;
    /// A sorter preview's width with its border: 200 (viewer.md 「치수」 여러 슬라이드 · 미리
    /// 보기: 200 × 112.5).
    pub const SORTER_WIDTH: f32 = 200.0;
    /// The least space a sorter row leaves between two previews and at its ends, and the
    /// distance from the top of one row's previews to the next's (viewer.md 「치수」 여러 슬라이드
    /// · 미리 보기: 19 이상, 행 간격 159).
    pub const SORTER_GAP: f32 = 19.0;
    pub const SORTER_ROW: f32 = 159.0;
    /// What a sorter row holds below its previews, the number among it: the row distance less
    /// the 112.5 a 16:9 preview 200 wide stands, so a slide of another shape keeps the space.
    pub const SORTER_ROW_GAP: f32 = SORTER_ROW - SORTER_WIDTH * 9.0 / 16.0;

    /// A sorter row `width` wide: how many previews it holds, as many as leave at least
    /// [`SORTER_GAP`] between them and at the ends, and the space the width left over gives
    /// each margin and each gap alike, so the grid stands centred and a short last row keeps
    /// the columns above it (viewer.md 「치수」 여러 슬라이드 · 미리 보기).
    #[must_use]
    pub fn sorter_row(width: f32) -> (usize, f32) {
        let fit = ((width - SORTER_GAP) / (SORTER_WIDTH + SORTER_GAP)).floor();
        let columns = if fit >= 1.0 { fit as usize } else { 1 };
        let space = (width - columns as f32 * SORTER_WIDTH) / (columns as f32 + 1.0);
        (columns, space.max(0.0))
    }
}

/// The animation timeline's clip colours (viewer.md 「모양」 시간 막대): the band and icon colour
/// of a kind of clip and the fill under it. The timeline widget is the editor's; the colours
/// are kept here with the others and held to viewer.md's table and to the editor's mockup.
pub mod timeline {
    use egui::Color32;

    /// The colours of one kind of clip.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct ClipColors {
        /// The band, the border and the icon.
        pub band: Color32,
        /// The fill of the clip.
        pub fill: Color32,
    }

    /// `#2E8B57` over `#E3F1E8`: an entrance effect's clip.
    pub const ENTRANCE: ClipColors = ClipColors {
        band: Color32::from_rgb(0x2E, 0x8B, 0x57),
        fill: Color32::from_rgb(0xE3, 0xF1, 0xE8),
    };
    /// `#B8860B` over `#FBF1D6`: an emphasis effect's clip.
    pub const EMPHASIS: ClipColors = ClipColors {
        band: Color32::from_rgb(0xB8, 0x86, 0x0B),
        fill: Color32::from_rgb(0xFB, 0xF1, 0xD6),
    };
    /// `#C0392B` over `#F8E1DE`: an exit effect's clip.
    pub const EXIT: ClipColors = ClipColors {
        band: Color32::from_rgb(0xC0, 0x39, 0x2B),
        fill: Color32::from_rgb(0xF8, 0xE1, 0xDE),
    };
    /// `#2F6FBF` over `#E1EAF8`: a motion path effect's clip.
    pub const MOTION_PATH: ClipColors = ClipColors {
        band: Color32::from_rgb(0x2F, 0x6F, 0xBF),
        fill: Color32::from_rgb(0xE1, 0xEA, 0xF8),
    };
    /// `#6B7280` over `#EEEEEE`: the hatched clip of an imported effect no authored component
    /// makes.
    pub const KEPT: ClipColors = ClipColors {
        band: Color32::from_rgb(0x6B, 0x72, 0x80),
        fill: Color32::from_rgb(0xEE, 0xEE, 0xEE),
    };
    /// `#47607F` over `#DCE3EC`: the transition clip of the presentation's step.
    pub const TRANSITION: ClipColors = ClipColors {
        band: Color32::from_rgb(0x47, 0x60, 0x7F),
        fill: Color32::from_rgb(0xDC, 0xE3, 0xEC),
    };
}

/// The animation display: the order tags on the slide and the animation pane's rows (viewer.md
/// 「치수」 창 · 애니메이션 표시).
pub mod animations {
    use egui::{Color32, Shadow};

    /// A tag's height, its width for one digit and what each further digit adds, its number's
    /// size, its corner radius, the space between it and its shape's left edge, and the space
    /// between the tags of one shape, which stand one under another (PowerPoint 16.114,
    /// measured).
    pub const TAG_HEIGHT: f32 = 17.0;
    pub const TAG_MIN_WIDTH: f32 = 22.5;
    pub const TAG_DIGIT: f32 = 7.0;
    pub const TAG_TEXT: f32 = 12.0;
    pub const TAG_RADIUS: u8 = 2;
    pub const TAG_OFFSET: f32 = 8.0;
    pub const TAG_GAP: f32 = 5.5;
    /// A tag's fill and its edge, as PowerPoint draws them over a slide.
    pub const TAG_FILL: Color32 = Color32::from_rgb(0xF7, 0xF7, 0xF7);
    pub const TAG_EDGE: Color32 = Color32::from_rgb(0x8B, 0x8B, 0x8B);
    /// A tag's number, or the bolt of an effect a click on a shape starts, this big.
    pub const TAG_BOLT: [f32; 2] = [7.0, 11.0];
    pub const TAG_INK: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
    /// A pane row's height, the width of its step column, the icons in it and the space
    /// between its parts.
    pub const ROW_HEIGHT: f32 = 28.0;
    pub const STEP_WIDTH: f32 = 28.0;
    pub const ROW_ICON: f32 = 16.0;
    pub const ROW_GAP: f32 = 6.0;
    /// The pane's row text.
    pub const ROW_TEXT: f32 = 12.5;
    /// The heading above the effects a click on a shape starts: the space above it, its height,
    /// its left inset and its text size.
    pub const HEAD_ABOVE: f32 = 8.0;
    pub const HEAD_HEIGHT: f32 = 28.0;
    pub const HEAD_INSET: f32 = 6.0;
    pub const HEAD_TEXT: f32 = 12.0;
    /// A field of the pane's sections and the space above and below its label (mockup
    /// `.vae-field`: 28 high, corners 4; `.vae-body label`: 4 above, 2 below).
    pub const FIELD_HEIGHT: f32 = 28.0;
    pub const FIELD_RADIUS: u8 = 4;
    pub const LABEL_ABOVE: f32 = 4.0;
    pub const LABEL_BELOW: f32 = 2.0;
    /// The space above a section's checkbox (mockup `.vae-check`).
    pub const CHECK_ABOVE: f32 = 6.0;
    /// The space above a list under its radio item, and above the next item, so that two items
    /// with nothing between them stand 24 apart (mockup `.vae-body .radio`).
    pub const STARTER_GAP: f32 = 6.0;
    /// The space above each folded section, and the space between a section's body and the
    /// pane's sides when the sections stand across the pane's whole width (mockup `.vae-fold`:
    /// 8 above; `.vae-body`: 14 at the sides).
    pub const SECTION_GAP: f32 = 8.0;
    pub const SECTION_BODY_INSET: i8 = 14;
    /// The colour of an effect's icon by its class: an entrance green, an emphasis yellow, an
    /// exit red, a motion path blue, and grey for the rest.
    pub const ENTRANCE: Color32 = Color32::from_rgb(0x10, 0x7C, 0x10);
    pub const EMPHASIS: Color32 = Color32::from_rgb(0xC1, 0x9C, 0x00);
    pub const EXIT: Color32 = Color32::from_rgb(0xC4, 0x2B, 0x1C);
    pub const PATH: Color32 = Color32::from_rgb(0x1B, 0x6E, 0xC2);
    pub const OTHER: Color32 = Color32::from_rgb(0x6E, 0x6E, 0x6E);
    /// The mark after the name of a preserved effect's row: its text size, its padding at
    /// either side, its corner radius, its text, edge and fill (mockup `.chip.def`).
    pub const MARK_TEXT: f32 = 10.5;
    pub const MARK_PAD: f32 = 5.0;
    pub const MARK_RADIUS: u8 = 9;
    pub const MARK_INK: Color32 = Color32::from_rgb(0x6B, 0x6B, 0x6B);
    pub const MARK_EDGE: Color32 = Color32::from_rgb(0xD0, 0xD0, 0xD0);
    pub const MARK_FILL: Color32 = Color32::from_rgb(0xF4, 0xF4, 0xF4);
    /// The row a drag carries over the list: its inset from the list's left and right sides,
    /// its corner radius, the space before its icon, its opacity and its shadow (mockup
    /// `.ea-ghost`: left 40, right 10, corners 4, padding 8, opacity .7, shadow 0 2 6 at .18).
    pub const GHOST_LEFT: f32 = 40.0;
    pub const GHOST_RIGHT: f32 = 10.0;
    pub const GHOST_RADIUS: u8 = 4;
    pub const GHOST_PAD: f32 = 8.0;
    pub const GHOST_OPACITY: f32 = 0.7;
    pub const GHOST_SHADOW: Shadow = Shadow {
        offset: [0, 2],
        blur: 6,
        spread: 0,
        color: Color32::from_black_alpha(46),
    };
}

/// The comment markers on the slide (viewer.md 「치수」 창 · 메모 표식, PowerPoint 16.114,
/// measured): their size in screen points at every zoom, where they stand by the comment's place,
/// and their colours.
pub mod comments {
    use egui::Color32;

    /// A marker's box, its width, height and corner radius.
    pub const MARKER_WIDTH: f32 = 25.0;
    pub const MARKER_HEIGHT: f32 = 21.0;
    pub const MARKER_RADIUS: u8 = 3;
    /// Its tail, from the box's bottom between these distances from the box's left, down this
    /// far to its tip under the first of them.
    pub const TAIL_LEFT: f32 = 7.5;
    pub const TAIL_RIGHT: f32 = 15.0;
    pub const TAIL: f32 = 5.5;
    /// Where a marker stands: its box's left this far left of the comment's place, its tip this
    /// far below it.
    pub const PLACE_LEFT: f32 = 4.4;
    pub const PLACE_BELOW: f32 = 3.3;
    /// The marker of the comments with no place: three bubbles, each behind the one before it
    /// this far right and up, standing this far in from the slide's right edge at its top.
    pub const STACK_STEP_X: f32 = 5.5;
    pub const STACK_STEP_Y: f32 = 6.0;
    pub const STACK_INSET: f32 = 1.0;
    /// A marker's fill and edge. The active thread's marker is filled in the accent's soft
    /// colour with an accent edge.
    pub const FILL: Color32 = Color32::from_rgb(0xFA, 0xFA, 0xFA);
    pub const EDGE: Color32 = Color32::from_rgb(0x3D, 0x3D, 0x3D);
}
