//! The tokens of the look: the colours that do not follow the theme (the themed ones are the
//! [`palette`](crate::palette)'s), the content widths of an information page and the sizes
//! the widgets are drawn at, in screen points.
//!
//! Every value comes from the public viewer design (`slideglance-builder`
//! `docs/design/viewer.md` 「모양」) or, where that design names a widget without its numbers,
//! from the viewer frames of the editor's UI mockup (`slideglance-editor`
//! `docs/design/mockup`), which viewer.md names as the source of a value it calls 「목업」.
//! Each constant says which.

use egui::Color32;

/// What the dark menu of the presenter view and the show controls is drawn in (viewer.md
/// 「치수」 발표자 보기 · 메뉴, and the row under the pointer from the mockup `.vw-menu div.hov`).
pub mod dark_menu {
    use egui::Color32;

    /// `#2B2B2B`: the menu's background.
    pub const FILL: Color32 = Color32::from_rgb(0x2B, 0x2B, 0x2B);
    /// `#3D3D3D`: its border, its separators and the row under the pointer.
    pub const BORDER: Color32 = Color32::from_rgb(0x3D, 0x3D, 0x3D);
    /// `#E0E0E0`: a row's name.
    pub const TEXT: Color32 = Color32::from_rgb(0xE0, 0xE0, 0xE0);
    /// `#8A8A8A`: a row's shortcut.
    pub const SHORTCUT: Color32 = Color32::from_rgb(0x8A, 0x8A, 0x8A);
}

/// Dark surfaces, drawn dark in both themes: a page shown on the whole screen or in a window
/// view, the panel beside it, and the bars and tools drawn on them (viewer.md 「치수」 발표자
/// 보기, 슬라이드 쇼 and 읽기용 보기).
pub mod dark {
    use egui::Color32;

    /// `#000000`: what a page shown on the whole screen or in a window view leaves around it,
    /// and a screen with no page (viewer.md 「치수」 읽기용 보기 · 슬라이드).
    pub const BLACK: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
    /// `#191919`: the panel beside a page shown on the whole screen (viewer.md 「치수」 발표자
    /// 보기).
    pub const PANEL: Color32 = Color32::from_rgb(0x19, 0x19, 0x19);
    /// `#A3A3A3`: text on the dark panel and on a screen with no page (viewer.md 「치수」 발표자
    /// 보기, 슬라이드 쇼 · 끝 화면 문구).
    pub const TEXT: Color32 = Color32::from_rgb(0xA3, 0xA3, 0xA3);
    /// `#303030`: separators on the dark panel (viewer.md 「치수」 발표자 보기).
    pub const LINE: Color32 = Color32::from_rgb(0x30, 0x30, 0x30);
    /// `#B5B5B5`: the names and icons of the tools on the dark panel (viewer.md 「치수」 발표자
    /// 보기 · 위 도구).
    pub const TOOL_TEXT: Color32 = Color32::from_rgb(0xB5, 0xB5, 0xB5);
    /// White at 16 % (premultiplied): a tool under the pointer on the dark surfaces (viewer.md
    /// 「치수」 슬라이드 쇼 · 쇼 도구 막대).
    pub const TOOL_HOVER: Color32 = Color32::from_rgba_premultiplied(41, 41, 41, 41);
    /// A tools bar button's icon and name in white, the name 14 points (mockup `.vw-ctl span`,
    /// `.vw-ctl span.vk-lab`).
    pub const TOOLS_INK: Color32 = Color32::WHITE;
    pub const TOOLS_TEXT: f32 = 14.0;
    /// The bar in the band under a page shown in a window view: 34 high (the band PowerPoint
    /// leaves under a 16:9 slide in a 1600 x 1000 window), 12 from the window's sides, its
    /// buttons and text 4 apart (viewer.md 「치수」 읽기용 보기 · 읽기 막대).
    pub const BAR_HEIGHT: f32 = 34.0;
    pub const BAR_MARGIN: i8 = 12;
    pub const BAR_GAP: f32 = 4.0;
    /// A window view's title bar: 32 high in `#FFFFFF`, its title in `#595959` starting 3.5
    /// right of the window buttons' room (viewer.md 「치수」 읽기용 보기 · 제목 표시줄; the
    /// capture's title starts at 85.5 in a window whose buttons take 82).
    pub const TITLE_HEIGHT: f32 = 32.0;
    pub const TITLE_GAP: f32 = 3.5;
}

/// How opaque a disabled button's icon is painted: the same path at 35 % (viewer.md 「아이콘」).
pub const DISABLED_OPACITY: f32 = 0.35;

/// The widest an information page's content column grows: title, lists, tables and button
/// rows (viewer.md 「정보 쪽」).
pub const CONTENT_WIDTH: f32 = 960.0;

/// The widest a paragraph inside the content column grows (viewer.md 「정보 쪽」).
pub const PROSE_WIDTH: f32 = 720.0;

/// The widest an empty-state or error notice centred in the page grows (viewer.md 「정보 쪽」).
pub const NOTICE_WIDTH: f32 = 560.0;

/// The widest a summary or preview column right of the content column grows (viewer.md
/// 「정보 쪽」).
pub const SIDE_WIDTH: f32 = 360.0;

/// The gap between the content column and the side column (viewer.md 「정보 쪽」).
pub const SIDE_GAP: f32 = 28.0;

/// Text sizes, in points.
pub mod text {
    /// The toolbar, message bars, fields and menus of the list views (viewer.md 「치수」 창,
    /// 「색」 메시지 막대).
    pub const BODY: f32 = 12.5;
    /// The status bar (viewer.md 「치수」 창).
    pub const STATUS: f32 = 12.0;
    /// The speaker notes pane (viewer.md 「치수」 창: 노트 13).
    pub const NOTES: f32 = 13.0;
    /// A secondary button's and a checkbox's text (mockup `.pbtn`, `.check`).
    pub const SMALL: f32 = 12.0;
    /// A large button's text and the recent list's rows (mockup `.vw-openrow .pbtn`,
    /// `.bs-list .r`).
    pub const LARGE: f32 = 13.0;
    /// An empty area's notice title and its hint (mockup `.vw-empty h3`, `.vw-empty`).
    pub const NOTICE_TITLE: f32 = 18.0;
    pub const NOTICE_HINT: f32 = 14.0;
    /// A dialog's heading (mockup `.dlg .dh`).
    pub const DIALOG_TITLE: f32 = 13.5;
    /// An information page's title (viewer.md 「정보 쪽」 시작 쪽).
    pub const PAGE_TITLE: f32 = 24.0;
    /// The presenter view's top tools' names (viewer.md 「치수」 발표자 보기 · 위 도구: 이름 12).
    pub const DARK_TOOL: f32 = 12.0;
    /// The dark menu's row names at a pointer: PowerPoint's menu text, 13 (viewer.md 「치수」
    /// 발표자 보기 · 메뉴).
    pub const DARK_MENU: f32 = 13.0;
    /// The dark menu's shortcuts at a pointer (viewer.md 「치수」 발표자 보기 · 메뉴).
    pub const DARK_MENU_SHORTCUT: f32 = 12.0;
    /// A light menu row's shortcut (mockup `.popmenu small`).
    pub const MENU_SHORTCUT: f32 = 10.5;
    /// The line under a name in a status indicator's popover: the slides it is used on, why it
    /// was not read (mockup `.vw-popr small`).
    pub const POPOVER_DETAIL: f32 = 11.0;
    /// The hint at the foot of a status indicator's popover (mockup `.vw-popf`).
    pub const POPOVER_HINT: f32 = 11.5;
}

/// The tint an image is drawn with to show its own pixels: a slide's picture, the logo. It is
/// the same in both themes, since a slide is drawn as authored.
pub const AS_DRAWN: Color32 = Color32::WHITE;

/// The width of every line and border the widgets draw.
pub const LINE_WIDTH: f32 = 1.0;

/// How much of the selection colour a text selection is drawn in: the find highlight's 22 %
/// (viewer.md 「치수」 찾기).
pub const SELECTION_OPACITY: f32 = 0.22;

/// How wide the strip along a pane's edge that takes a drag to resize it is, centred on the edge.
pub const RESIZE_REACH: f32 = 8.0;

/// The find's marks and its results list (viewer.md 「치수」 찾기, mockup `.vw-hl`, `.vw-fres`,
/// `.vw-thumbs .vw-hit`).
pub mod find {
    /// How much of the selection colour the current hit is drawn in: 38 %.
    pub const CURRENT_OPACITY: f32 = 0.38;
    /// The selection-colour outline around the current hit, and around the element a comment
    /// points at.
    pub const CURRENT_OUTLINE: f32 = 3.0;
    /// The results list's width, and its space from the slide area's right and top edges.
    pub const RESULTS_WIDTH: f32 = 330.0;
    pub const RESULTS_RIGHT: f32 = 12.0;
    pub const RESULTS_TOP: f32 = 10.0;
    /// The results list's text, its rows' padding, the place column and its corner radius.
    pub const RESULTS_TEXT: f32 = 12.5;
    pub const ROW_PADDING: [f32; 2] = [12.0, 7.0];
    pub const PLACE_WIDTH: f32 = 74.0;
    pub const RESULTS_RADIUS: u8 = 8;
    /// The most rows the results list shows before it scrolls.
    pub const RESULTS_HEIGHT: f32 = 420.0;
    /// A badge on a preview: its text, height, corner radius, padding and space from the
    /// preview's top right corner (the hit count and 「방금 바뀜」 alike).
    pub const BADGE_TEXT: f32 = 10.5;
    pub const BADGE_HEIGHT: f32 = 16.0;
    pub const BADGE_PADDING: f32 = 5.0;
    pub const BADGE_INSET: f32 = 4.0;
}

/// The sides of the icon sizes, in points ([`IconSize`](crate::IconSize)).
pub mod icon {
    /// A message bar's close button and a checkbox's mark (mockup `.fx-msg-x`).
    pub const S12: u16 = 12;
    /// A button's and a text field's icon (mockup `.pbtn`, `.vtool .find`).
    pub const S14: u16 = 14;
    /// The status bar (viewer.md 「치수」 창).
    pub const S15: u16 = 15;
    /// A message bar (viewer.md 「색」 메시지 막대) and a large button (mockup
    /// `.vw-openrow .pbtn`).
    pub const S16: u16 = 16;
    /// The backstage menu's rows (mockup `.bs-menu svg`).
    pub const S18: u16 = 18;
    /// A toolbar button (viewer.md 「위젯」), the presenter view's top tools and the recent
    /// list's rows (mockup `.bs-list .r`).
    pub const S20: u16 = 20;
    /// The presenter view's bottom tools and the show controls (viewer.md 「치수」).
    pub const S28: u16 = 28;
    /// A large button of the editor's ribbon (mockup `.big .bi svg`).
    pub const S32: u16 = 32;
    /// A slide that could not be drawn (viewer.md 「치수」 창 · 그리지 못한 슬라이드).
    pub const S48: u16 = 48;
}

/// Popovers and the light menu (viewer.md 「위젯」 팝오버와 메뉴; mockup `.vw-pop`, `.vw-ddm`).
pub mod popover {
    use egui::{Color32, Margin, Shadow};

    /// The corner radius (viewer.md).
    pub const RADIUS: u8 = 8;
    /// The shadow: 0 8 24 at 18 % black (mockup `.vw-pop`, `.vw-ddm`).
    pub const SHADOW: Shadow = Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(46),
    };
    /// The space above and below the rows (mockup `.vw-ddm`).
    pub const MARGIN: Margin = Margin::symmetric(0, 4);
    /// A status indicator's popover: its width (viewer.md 「위젯」 상태 표시의 팝오버; mockup
    /// `.vw-pop`).
    pub const REPORT_WIDTH: f32 = 380.0;
    /// The space at a report header's ends and above and below its text (mockup `.vw-poph`).
    pub const HEADER_PADDING: (f32, f32) = (14.0, 9.0);
    /// The space at a report row's ends and above and below its text (mockup `.vw-popr`).
    pub const ROW_PADDING: (f32, f32) = (14.0, 7.0);
    /// The space at a report hint's ends and above and below its text (mockup `.vw-popf`).
    pub const HINT_PADDING: (f32, f32) = (14.0, 8.0);
    /// The column of the arrow between a name and what stands in for it, and the gap on each
    /// side of it (mockup `.vw-popr`: `1fr 18px 1fr`, gap 6).
    pub const ARROW_COLUMN: f32 = 18.0;
    pub const ROW_GAP: f32 = 6.0;
}

/// Menu rows (mockup `.vw-ddm div`, `.popmenu hr`, `.vw-menu div`, `.vw-menu hr`; the dark
/// menu's numbers are viewer.md 「치수」 발표자 보기 · 메뉴).
pub mod menu {
    use egui::{Color32, Margin, Shadow};

    /// A light row's space at its ends and above and below its text (a row 24 high, as PowerPoint's
    /// menu rows are: 80-menu-02 of the editor's PowerPoint reference).
    pub const LIGHT_PADDING: (f32, f32) = (14.0, 4.5);
    /// A light menu's narrowest width (mockup `.vw-ddm`).
    pub const LIGHT_MIN_WIDTH: f32 = 170.0;
    /// The space above and below a light separator (mockup `.popmenu hr`).
    pub const LIGHT_SEPARATOR_MARGIN: f32 = 4.0;
    /// A dark row's space at its ends and above and below its text (viewer.md: 4 x 16, a row
    /// 24 high as PowerPoint's menu rows are).
    pub const DARK_PADDING: (f32, f32) = (16.0, 4.0);
    /// A dark menu's narrowest width (viewer.md: 196 or more).
    pub const DARK_MIN_WIDTH: f32 = 196.0;
    /// The dark menu's corner radius (viewer.md).
    pub const DARK_RADIUS: u8 = 10;
    /// The space above and below a dark separator (mockup `.vw-menu hr`).
    pub const DARK_SEPARATOR_MARGIN: f32 = 5.0;
    /// The space above and below the dark menu's rows (mockup `.vw-menu`).
    pub const DARK_MARGIN: Margin = Margin::symmetric(0, 4);
    /// The dark menu's shadow: 0 12 32 at 50 % black (mockup `.vw-menu`).
    pub const DARK_SHADOW: Shadow = Shadow {
        offset: [0, 12],
        blur: 32,
        spread: 0,
        color: Color32::from_black_alpha(128),
    };
    /// The gap between a row's icon and its name, and between its name and its shortcut.
    pub const ICON_GAP: f32 = 8.0;
    pub const SHORTCUT_GAP: f32 = 30.0;
    /// At the touch sizes: a light menu's names 13.5 with 16 at the ends; a dark menu's names
    /// 14 and keys 12.5 with 18 at the ends, at least 280 wide (mockup `.vk-win
    /// .popmenu.vk-menu div`, `.vk-full .vk-menu.popmenu`).
    pub const TOUCH_LIGHT_TEXT: f32 = 13.5;
    pub const TOUCH_LIGHT_PADDING: f32 = 16.0;
    pub const TOUCH_DARK_TEXT: f32 = 14.0;
    pub const TOUCH_DARK_SHORTCUT: f32 = 12.5;
    pub const TOUCH_DARK_PADDING: f32 = 18.0;
    pub const TOUCH_DARK_MIN_WIDTH: f32 = 280.0;
}

/// The toolbar (viewer.md 「창 구성」, 「치수」 창; mockup `.vtool`, `.sm`, `.vsep`).
pub mod toolbar {
    use egui::Margin;

    /// The row's height (viewer.md 「창 구성」 도구 막대, 33~73).
    pub const TOOLBAR_HEIGHT: f32 = 40.0;
    /// A button's height (viewer.md 「치수」 창).
    pub const BUTTON_HEIGHT: f32 = 28.0;
    /// The space at the row's ends and above and below its buttons (mockup `.vtool`).
    pub const MARGIN: Margin = Margin::symmetric(10, 6);
    /// The gap between buttons (mockup `.vtool`).
    pub const BUTTON_GAP: f32 = 4.0;
    /// Space left and right of a button's content (mockup `.sm`).
    pub const PADDING: f32 = 5.0;
    /// Space between a button's icon and its name (mockup `.sm`).
    pub const GAP: f32 = 4.0;
    /// A button's corner radius (mockup `.sm`).
    pub const RADIUS: u8 = 4;
    /// A separator's height and the space either side of it (mockup `.vsep`).
    pub const SEPARATOR_HEIGHT: f32 = 18.0;
    pub const SEPARATOR_MARGIN: f32 = 3.0;
}

/// The window's bars and panes (viewer.md 「창 구성」, 「치수」 창).
pub mod window {
    /// The title bar's height (viewer.md 「치수」 창 · 제목 표시줄, 0~33).
    pub const TITLE_BAR_HEIGHT: f32 = 33.0;
    /// The room the macOS window buttons (close, minimize, zoom) take at the left end of a title
    /// bar the app draws under them, up to where its own buttons start: the mockup's
    /// `.titlebar` padding 12, the three 12 point lights 8 apart and their margin 18.
    pub const WINDOW_BUTTONS_WIDTH: f32 = 82.0;
    /// The title bar's buttons (viewer.md 「치수」 창 · 제목 표시줄 단추, PowerPoint 16.114's quick
    /// access, measured): the first stands 100 from the window's left edge when the window has
    /// the system's buttons, each 28 wide with no space between them, its icon 16 in its middle.
    pub const TITLE_BUTTONS_LEFT: f32 = 100.0;
    pub const TITLE_BUTTON_WIDTH: f32 = 28.0;
    pub const TITLE_BUTTON_HEIGHT: f32 = 24.0;
    /// The space between the title bar's buttons and the presentation's name, and between the
    /// name's icon, the name and its state (mockup `.titlebar` gap 10, `.doc-title` gap 6).
    pub const TITLE_GAP: f32 = 6.0;
    /// The slide list's width (viewer.md 「치수」 창 · 슬라이드 목록).
    pub const SLIDE_LIST_WIDTH: f32 = 252.0;
    /// The comments pane's width (viewer.md 「창 구성」 메모 창).
    pub const COMMENTS_WIDTH: f32 = 300.0;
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
    /// The smallest window the apps open (the mockup's 「뷰어 · 작은 창의 시작 쪽」, 800 × 600).
    pub const MIN_WINDOW: [f32; 2] = [800.0, 600.0];
}

/// The status bar (viewer.md 「창 구성」; mockup `.status`, `.status .seg`, `.status .vb`).
pub mod status {
    use egui::Margin;

    /// The bar's height (viewer.md 「창 구성」 상태 표시줄, 973~1000): the 「상태 표시줄 높이」
    /// setting's 「보통」.
    pub const STATUS_BAR_HEIGHT: f32 = 27.0;
    /// The bar's heights the 「상태 표시줄 높이」 setting chooses: 「작게」, 「보통」 and 「크게」
    /// (viewer.md 「치수」 상태 표시줄 높이).
    pub const STATUS_BAR_HEIGHTS: [f32; 3] = [23.0, STATUS_BAR_HEIGHT, 31.0];
    /// The space at the bar's ends and above and below its segments (mockup `.status`).
    pub const MARGIN: Margin = Margin::symmetric(12, 3);
    /// The gap between segments (mockup `.status`).
    pub const SEGMENT_GAP: f32 = 16.0;
    /// A segment's height and an icon-only segment's width (mockup `.status .vb`).
    pub const SEGMENT_HEIGHT: f32 = 20.0;
    pub const ICON_BUTTON_WIDTH: f32 = 26.0;
    /// Space between a segment's icon and its name (mockup `.status .seg`).
    pub const GAP: f32 = 4.0;
    /// Space left and right of a segment that is on (mockup `.status .seg.on`).
    pub const ON_PADDING: f32 = 6.0;
    /// A segment's corner radius (mockup `.status .seg.on`).
    pub const RADIUS: u8 = 4;
}

/// The status bar's zoom control (mockup `statusbar` `.zoom`, `.zoom .track`, `.zoom .track i`).
pub mod zoom {

    /// The space between its parts.
    pub const GAP: f32 = 6.0;
    /// The track: 100 x 3, `#B8B8B8`, rounded.
    pub const TRACK_WIDTH: f32 = 100.0;
    pub const TRACK_HEIGHT: f32 = 3.0;
    pub const TRACK_RADIUS: u8 = 2;
    /// The thumb: a 13 point white circle with a `#A0A0A0` border.
    pub const THUMB: f32 = 13.0;
    /// 「−」 and 「+」: the corner of their pointer-over fill (each is as wide as its glyph).
    pub const SIGN_RADIUS: u8 = 4;
}

/// The keyboard shortcuts sheet (viewer.md 「치수」 키보드 바로 가기; mockup `.vw-ktab`, `.vw-kg`,
/// `.vw-kg h4`, `.vw-kg div`, `.vw-kg kbd`).
pub mod keys {

    /// The space between two cards side by side.
    pub const CARD_GAP: f32 = 14.0;
    /// A card's corner and the space inside it (12 at its sides, 8 above and below); its border
    /// is the palette's `keys_card_border`.
    pub const CARD_RADIUS: u8 = 8;
    pub const CARD_PADDING: (i8, i8) = (12, 8);
    /// A card's heading: 13 bold, 2 above it and 6 below.
    pub const HEADING_SIZE: f32 = 13.0;
    pub const HEADING_ABOVE: f32 = 2.0;
    pub const HEADING_BELOW: f32 = 6.0;
    /// A row: 3 above and below, the gap between its name and its keys, and the line above it,
    /// `#F3F3F3`.
    pub const ROW_PADDING: f32 = 3.0;
    pub const ROW_GAP: f32 = 10.0;
    /// A key cap: 11.5 text, `#F1F1F1` with a `#D6D6D6` border, a corner of 4 and 5 at its
    /// sides.
    pub const CAP_TEXT: f32 = 11.5;
    pub const CAP_RADIUS: u8 = 4;
    pub const CAP_PADDING: f32 = 5.0;
}

/// The primary and secondary buttons (mockup `.pbtn`, `.vw-openrow .pbtn`).
pub mod button {
    use crate::icons::IconSize;

    /// The sizes of a button: its text, the space around it, its icon and the gap after the
    /// icon.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct ButtonMetrics {
        /// Its text size.
        pub text: f32,
        /// Space at its ends and above and below its text.
        pub padding: (f32, f32),
        /// Its icon's size.
        pub icon: IconSize,
        /// The gap after the icon.
        pub gap: f32,
    }

    /// A button's corner radius (mockup `.pbtn`).
    pub const RADIUS: u8 = 5;
    /// A dialog's, a message bar's and a page's button at the touch sizes, at least the touch
    /// target high, 8 round (mockup `.vk-win .msgbar .pbtn`, `.vk-win .dlg .pbtn`).
    pub const TOUCH: ButtonMetrics = ButtonMetrics {
        text: super::touch::TEXT,
        padding: (16.0, 5.0),
        icon: IconSize::S14,
        gap: 5.0,
    };
    pub const TOUCH_RADIUS: u8 = 8;
    /// A dialog's, a message bar's and a page row's button (mockup `.pbtn`).
    pub const REGULAR: ButtonMetrics = ButtonMetrics {
        text: super::text::SMALL,
        padding: (10.0, 5.0),
        icon: IconSize::S14,
        gap: 5.0,
    };
    /// The start page's 「찾아보기…」 (mockup `.vw-openrow .pbtn`).
    pub const LARGE: ButtonMetrics = ButtonMetrics {
        text: super::text::LARGE,
        padding: (14.0, 6.0),
        icon: IconSize::S16,
        gap: 6.0,
    };
}

/// A warning line in a dialog (mockup `.vw-warnline`): a 14 point icon and a 12 point text, top
/// aligned, 6 apart.
pub mod warning_line {
    /// Space between the icon and the text.
    pub const GAP: f32 = 6.0;
    /// How far the icon stands below the line's top.
    pub const ICON_DROP: f32 = 1.0;
}

/// The message bar (mockup `.msgbar`).
pub mod message {
    /// Space at the bar's ends and above and below its content.
    pub const PADDING: (f32, f32) = (14.0, 7.0);
    /// At the touch sizes: 14 at the left, the touch gap at the right, 4 above and below
    /// (mockup `.vk-win .msgbar`), as (left, right, vertical).
    pub const TOUCH_PADDING: (f32, f32, f32) = (14.0, 8.0, 4.0);
    /// Space between the icon, the text, the buttons and the close button.
    pub const GAP: f32 = 10.0;
    /// The progress bar after the text of a bar telling of a download (「글꼴 받는 중」):
    /// its size, its corners' radius and the space before it (mockup `.vw-fprog`).
    pub const PROGRESS_WIDTH: f32 = 160.0;
    pub const PROGRESS_HEIGHT: f32 = 5.0;
    pub const PROGRESS_RADIUS: u8 = 3;
    pub const PROGRESS_GAP: f32 = 8.0;
}

/// The dialog frame (mockup `.scrim`, `.dlg`, `.dlg .dh`, `.dlg .db`, `.dlg .df`).
pub mod dialog {
    use egui::{Color32, Margin, Shadow};

    /// A dialog's width unless its kind has its own (mockup `.dlg`).
    pub const DIALOG_WIDTH: f32 = 560.0;
    /// 「PDF로 내보내기」 (viewer.md 「PDF로 내보내기」: 너비 500).
    pub const EXPORT_WIDTH: f32 = 500.0;
    /// A question before an action, as the overwrite question (viewer.md 「PDF로 내보내기」 같은
    /// 이름: 대화상자(너비 460); mockup 「뷰어 · PDF 덮어쓰기 확인」 `.dlg`).
    pub const QUESTION_WIDTH: f32 = 460.0;
    /// The backdrop: black at 18 % (mockup `.scrim`).
    pub const BACKDROP: Color32 = Color32::from_black_alpha(46);
    /// The box's corner radius.
    pub const RADIUS: u8 = 10;
    /// The box's shadow: 0 16 48 at 30 % black.
    pub const SHADOW: Shadow = Shadow {
        offset: [0, 16],
        blur: 48,
        spread: 0,
        color: Color32::from_black_alpha(77),
    };
    /// The space around the heading, the body and the button row.
    pub const HEADING_MARGIN: Margin = Margin::symmetric(16, 12);
    pub const BODY_MARGIN: Margin = Margin::symmetric(16, 14);
    pub const FOOTER_MARGIN: Margin = Margin::symmetric(16, 10);
    /// The gap between buttons, and between the body's items.
    pub const BUTTON_GAP: f32 = 8.0;
    pub const BODY_GAP: f32 = 10.0;
}

/// The text field (viewer.md 「위젯」 글자 칸; mockup `.vtool .find`, `.vw-find .vw-fi`).
pub mod field {
    /// Its height on the ribbon, a pane and a toolbar, and in a dialog (viewer.md 「위젯」 글자 칸,
    /// 대화상자 글자 칸; PowerPoint 16.114's fields, measured).
    pub const HEIGHT: f32 = 24.0;
    pub const DIALOG_HEIGHT: f32 = 25.5;
    /// The toolbar's find field's width (viewer.md 「창 구성」 도구 막대: 찾기 칸 너비 240).
    pub const FIND_WIDTH: f32 = 240.0;
    /// The narrowest the find field is drawn in a narrow window before it becomes an icon
    /// button (viewer.md 「창 구성」 좁은 창: 너비 160).
    pub const FIND_NARROW: f32 = 160.0;
    /// Its corner radius, the space at its ends and between its icon and its text.
    pub const RADIUS: u8 = 6;
    pub const PADDING: f32 = 8.0;
    pub const GAP: f32 = 6.0;
    /// The focus ring's width (`box-shadow 0 0 0 2px`).
    pub const RING: f32 = 2.0;
}

/// The checkbox (mockup `.check`, `.check i`, `.vw-sr small`).
pub mod checkbox {
    /// The box's side and corner radius, the gap before the label and the row's height.
    pub const BOX: f32 = 13.0;
    pub const RADIUS: u8 = 3;
    pub const GAP: f32 = 5.0;
    pub const HEIGHT: f32 = 22.0;
    /// The space between a label and its description.
    pub const DESCRIPTION_GAP: f32 = 2.0;
    /// The length of the bar a mixed box shows.
    pub const MIXED_BAR: f32 = 7.0;
}

/// The settings row (viewer.md 「위젯」 설정 행; mockup `.vw-sr`, `.vw-sr small`).
pub mod settings {
    /// The value column's width (viewer.md).
    pub const SETTING_VALUE_WIDTH: f32 = 280.0;
    /// The space above and below a row, between its columns, and between its name and its
    /// description.
    pub const PADDING: f32 = 11.0;
    pub const COLUMN_GAP: f32 = 24.0;
    pub const DESCRIPTION_GAP: f32 = 2.0;
    /// A group's title size and the space below it, and the space below a group (mockup
    /// `.vw-sg h4`, `.vw-sg`).
    pub const GROUP_TITLE: f32 = 14.0;
    pub const GROUP_TITLE_GAP: f32 = 4.0;
    pub const GROUP_GAP: f32 = 24.0;
    /// The width of the small number dropdown beside 「목록 지우기」 (mockup `.vw-num`).
    pub const NUMBER_DROPDOWN_WIDTH: f32 = 64.0;
}

/// The backstage menu on the left of the settings page and of the editor's 파일 tab (viewer.md
/// 「치수」 설정 쪽 왼쪽 메뉴; mockup `.bs-menu`, `.bs-menu span`, `.bs-menu span.on`,
/// `.bs-menu hr`).
pub mod backstage {

    /// The menu's width and fill (`#F0F0F0`).
    pub const MENU_WIDTH: f32 = 200.0;
    /// The space above the first row and below the last one.
    pub const MENU_PADDING: f32 = 10.0;
    /// The space between two rows.
    pub const ROW_GAP: f32 = 2.0;
    /// A row's space at its ends and above and below its name, and the gap between its icon
    /// and its name.
    pub const ROW_PADDING: (f32, f32) = (18.0, 9.0);
    pub const ICON_GAP: f32 = 10.0;
    /// A row's text size.
    pub const TEXT: f32 = 13.5;
    /// The chosen row's border at its left edge; its left space shrinks by as much.
    pub const CHOSEN_BORDER: f32 = 3.0;
    /// The space above and below a separator and at its ends; its colour is the palette's
    /// `menu_separator`.
    pub const SEPARATOR_MARGIN: (f32, f32) = (14.0, 8.0);
}

/// The dropdown that shows a chosen value in a box (mockup `.inp.dd`, `.vw-sr .vw-sc .inp`).
pub mod dropdown {
    /// The box's height and corner radius, the space at its ends and between its value and its
    /// arrow.
    pub const HEIGHT: f32 = 26.0;
    pub const RADIUS: u8 = 4;
    pub const PADDING: f32 = 6.0;
    pub const GAP: f32 = 6.0;
    /// The space between the box and its list below it, which is as wide as the box (mockup
    /// 「뷰어 · 설정 · 표시 언어 목록」 `.vw-ddm`; viewer.md 「위젯」 드롭다운).
    pub const LIST_GAP: f32 = 16.0;
}

/// The document variant bar under the toolbar (viewer.md 「창 구성」 변형 막대, 「문서 변형」; mockup
/// `.vw-vbar`).
pub mod variants {
    /// The bar's height, the space at its ends and between its parts.
    pub const HEIGHT: f32 = 36.0;
    pub const MARGIN_X: f32 = 12.0;
    pub const GAP: f32 = 10.0;
    /// A dropdown's height on the bar (mockup `.vw-vbar .vw-dd`) and its corner radius.
    pub const DROPDOWN_HEIGHT: f32 = 24.0;
    pub const DROPDOWN_RADIUS: u8 = 5;
    /// The least width of a dropdown: as wide as its value needs, and never narrower.
    pub const DROPDOWN_WIDTH: f32 = 0.0;
}

/// The about page (mockup `.vw-about`).
pub mod about {
    /// The logo's side, the gap between it and the text, and the app name's size.
    pub const LOGO: f32 = 112.0;
    pub const GAP: f32 = 28.0;
    pub const NAME: f32 = 26.0;
    /// The space above and below the app's name (mockup `.vw-about h2`: margin 6 0 4).
    pub const NAME_ABOVE: f32 = 6.0;
    pub const NAME_BELOW: f32 = 4.0;
    /// The width of the label column of the fact list (`dl`) and its gaps.
    pub const FACT_LABEL: f32 = 72.0;
    pub const FACT_GAP: (f32, f32) = (12.0, 6.0);
    /// The space above the facts and above the buttons.
    pub const FACTS_TOP: f32 = 18.0;
    pub const ACTIONS_TOP: f32 = 20.0;
    /// The breadcrumb above the license list: the space either side of its arrow and below it
    /// (mockup `.vw-crumb`).
    pub const CRUMB_GAP: f32 = 6.0;
    pub const CRUMB_BELOW: f32 = 10.0;
}

/// The table of names, licenses and uses (mockup `.vw-lic`).
pub mod table {
    /// A header cell's height and a row's height: the cell text with its space above and below
    /// (`padding 6px 8px` and `8px`), and the space at a cell's ends.
    pub const HEADER_PADDING: f32 = 6.0;
    pub const ROW_PADDING: f32 = 8.0;
    pub const CELL_PADDING: f32 = 8.0;
    /// The text size.
    pub const TEXT: f32 = 12.5;
    /// The width of the second and third columns as shares of the table's width.
    pub const LICENSE_SHARE: f32 = 0.25;
    pub const USED_BY_SHARE: f32 = 0.3;
    /// The font group table of 설정 › 글꼴: the name, size and state columns as shares of
    /// the table's width (the button takes the rest), the progress bar of a group being
    /// fetched, and the space after a state's mark (mockup `.vw-fonts`, `.vw-ok`).
    pub const FONT_SHARES: [f32; 3] = [0.45, 0.25, 0.2];
    pub const FONT_PROGRESS_WIDTH: f32 = 90.0;
    pub const FONT_MARK_GAP: f32 = 6.0;
}

/// The information page and the start page (mockup `.bs-page`, `.bs-page h3`,
/// `.vw-openrow`, `.bs-list`).
pub mod page {
    use egui::Margin;

    /// The space between the window body's edge and the page's content.
    pub const PAGE_MARGIN: Margin = Margin::symmetric(40, 30);
    /// The space under the title, between the open button and its hint, and above the
    /// recent list.
    pub const TITLE_GAP: f32 = 18.0;
    pub const OPEN_GAP: f32 = 14.0;
    pub const LIST_GAP: f32 = 28.0;
}

/// The list of errors under the notice of a presentation that did not build (viewer.md 「치수」
/// 창 · 오류 목록; mockup `.vw-diag`): its widest, a row's padding (across, down), the space
/// between a row's icon and its sentence, the corner radius, the sentence's and the place's sizes
/// and the space above the list.
pub mod errors {
    pub const WIDTH: f32 = 760.0;
    pub const ROW_PADDING: (f32, f32) = (14.0, 8.0);
    pub const ICON_GAP: f32 = 8.0;
    pub const RADIUS: u8 = 8;
    pub const TEXT: f32 = 12.5;
    pub const PLACE: f32 = 11.0;
    pub const GAP: f32 = 12.0;
}

/// An empty area's notice (mockup `.vw-empty`): the space between its title and its hint.
pub const NOTICE_GAP: f32 = 12.0;

/// A notice's progress bar under its hint (viewer.md 「치수」 창 진행 막대; mockup `.vw-prog`):
/// its size, its corner radius, the space above it, its track and its fill.
pub mod progress {
    use std::time::Duration;

    pub const WIDTH: f32 = 320.0;
    pub const HEIGHT: f32 = 6.0;
    pub const RADIUS: u8 = 3;
    pub const GAP: f32 = 12.0;
    /// A busy bar: its segment's share of the track, the time it takes to cross, and the
    /// interval between its frames.
    pub const BUSY_SEGMENT: f32 = 0.3;
    pub const BUSY_PERIOD: Duration = Duration::from_millis(1500);
    pub const BUSY_FRAME: Duration = Duration::from_millis(33);
}

/// The recent list (viewer.md 「상태의 소유와 한도」 최근 목록; mockup `.bs-list .r`).
pub mod recent {
    /// The most rows the list shows: the largest number the settings offer (viewer.md).
    pub const RECENT_LIMIT: usize = 20;
    /// The icon, location and date columns' widths, the gap between columns and a row's
    /// padding at its ends and above and below.
    pub const ICON_COLUMN: f32 = 26.0;
    pub const LOCATION_COLUMN: f32 = 220.0;
    pub const MODIFIED_COLUMN: f32 = 140.0;
    pub const COLUMN_GAP: f32 = 10.0;
    pub const ROW_PADDING: (f32, f32) = (6.0, 8.0);
    /// The empty list's sentence: its space at its ends and above and below (mockup
    /// 「뷰어 · 최근 목록 없음」 `.vo-none`: padding 18px 6px).
    pub const EMPTY_PADDING: (f32, f32) = (6.0, 18.0);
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
    /// 마침」) puts its name ([`super::dark::TOOLS_TEXT`] points, [`super::dark::TOOLS_INK`]) 8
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

/// A colour swatch (viewer.md 「치수」 색 칸, mockup `.vw-sw`): 20 across, 8 apart, a border of
/// black at 18 % (premultiplied); chosen, a white ring of 2 and a ring of the selection colour of
/// 2 outside it.
pub mod swatch {
    use egui::Color32;

    pub const SIDE: f32 = 20.0;
    pub const GAP: f32 = 8.0;
    /// The space between two rows of swatches in a grid (a colour menu's theme colours): the
    /// space between two swatches of a row.
    pub const ROW_GAP: f32 = GAP;
    pub const BORDER: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 46);
    pub const BORDER_WIDTH: f32 = 1.0;
    pub const RING_GAP: f32 = 2.0;
    pub const RING_WIDTH: f32 = 2.0;
    /// The white ring between a chosen swatch and its selection ring.
    pub const RING: Color32 = Color32::WHITE;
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

/// The width classes and the phone class (viewer.md 「너비 등급과 터치 배치」): a window this
/// wide or wider is of the wide or the regular class, and one whose short side is under
/// [`PHONE`] is a phone.
pub mod form {
    pub const WIDE: f32 = 1024.0;
    pub const REGULAR: f32 = 600.0;
    pub const PHONE: f32 = 500.0;
}

/// Touch input (viewer.md 「터치 치수」): what a widget is given in place of 「치수」 when the main
/// input is touch, and the distances that tell a swipe from a press.
pub mod touch {
    use egui::Vec2;

    /// In the show, two fingers drawn together to 70 % of their distance open the all-slides
    /// grid, spread to 140 % zoom the slide, and one finger held 0.5 s within 10 points is the
    /// laser pointer while it stays down (viewer.md 「터치 제스처」).
    pub const PINCH_GRID: f32 = 0.7;
    pub const SPREAD_ZOOM: f32 = 1.4;
    pub const LONG_PRESS: f64 = 0.5;
    pub const LONG_PRESS_REACH: f32 = 10.0;
    /// The least width and height of anything pressed, and the space between two of them.
    pub const TARGET: f32 = 44.0;
    pub const GAP: f32 = 8.0;
    /// The toolbar's and the page bar's height, and a message bar's least height (the target
    /// and 4 above and below it).
    pub const BAR: f32 = 52.0;
    /// The status bar's height: the 「상태 표시줄 높이」 setting's 「보통」, the target and 4 above
    /// and below it as the toolbar has.
    pub const STATUS: f32 = 52.0;
    /// The status bar's heights the 「상태 표시줄 높이」 setting chooses: 「작게」, no lower than
    /// the target, 「보통」 and 「크게」 (viewer.md 「터치 치수」 터치 상태 표시줄).
    pub const STATUS_HEIGHTS: [f32; 3] = [TARGET, STATUS, 60.0];
    /// The status bar's ends: 14 at the left, the gap at the right, and 4 above and below the
    /// targets at its standard height (mockup `.vk-win .status`).
    pub const STATUS_MARGIN: egui::Margin = egui::Margin {
        left: 14,
        right: 8,
        top: 4,
        bottom: 4,
    };
    /// Space left and right of a toolbar button's content at the touch sizes (mockup
    /// `.vk-win .vtool .sm`).
    pub const BUTTON_PADDING: f32 = 10.0;
    /// The text of toolbar buttons, menu rows, message bars and dialogs at the touch sizes
    /// (mockup `.vk-win .vtool .sm`, `.vk-win .msgbar`: 13px).
    pub const TEXT: f32 = 13.0;
    /// The slide strip under the slide in portrait and the narrow class: its height, its
    /// previews' size, the space between them and its insets (viewer.md 「터치 치수」).
    pub const STRIP: f32 = 132.0;
    pub const STRIP_PREVIEW: Vec2 = Vec2::new(160.0, 90.0);
    pub const STRIP_GAP: f32 = 12.0;
    pub const STRIP_INSET: Vec2 = Vec2::new(12.0, 10.0);
    /// A section's header in the strip: a box 8 round (mockup `.vk-strip .sect`).
    pub const SECTION_RADIUS: u8 = 8;
    /// The space a narrow window keeps at the information pages' sides and around a dialog.
    pub const MARGIN: f32 = 16.0;
    /// The space 「창에 맞춤」 keeps on every side of the slide in the phone class.
    pub const PHONE_SLIDE_MARGIN: f32 = 12.0;
    /// The notes pane's handle: its bar and the target around it (mockup `.vk-win .notes::before`).
    pub const HANDLE: Vec2 = Vec2::new(36.0, 4.0);
    /// The handle bar's middle stands this far inside the pane's edge (mockup: top 6, 4 high).
    pub const HANDLE_TOP: f32 = 8.0;
    /// The phone's slide list drawer: its width.
    pub const DRAWER: f32 = 252.0;
    /// A bottom sheet: its top corners and its handle (viewer.md 「휴대폰 등급」 대화상자).
    pub const SHEET_RADIUS: u8 = 14;
    pub const SHEET_HANDLE: Vec2 = Vec2::new(36.0, 5.0);
    /// Two presses 0.3 s and 22 points apart at most are a double press.
    pub const DOUBLE_PRESS: f64 = 0.3;
    pub const DOUBLE_PRESS_REACH: f32 = 22.0;
    /// A swipe moves at least 32 points, at least twice as far along its direction as across
    /// it, and starts more than 16 points inside the screen's edge.
    pub const SWIPE: f32 = 32.0;
    pub const SWIPE_RATIO: f32 = 2.0;
    pub const EDGE: f32 = 16.0;
}

/// A list whose rows fall into named groups (viewer.md 「치수」 여러 슬라이드 · 섹션 머리글,
/// 끌어 놓을 자리).
pub mod list {
    /// A section header's text size.
    pub const SECTION_TEXT: f32 = 12.0;
    /// A section header's height and the space before its text (왼쪽 6, 위 6).
    pub const SECTION_HEIGHT: f32 = 24.0;
    pub const SECTION_INSET: f32 = 6.0;
    /// The line a list draws where dragged rows or a dragged section would drop, in the accent
    /// colour.
    pub const DROP_LINE: f32 = 2.0;
    /// How near a list's top or bottom edge a drag scrolls the list toward it, and how far it
    /// scrolls in one frame there.
    pub const DRAG_SCROLL_EDGE: f32 = 32.0;
    pub const DRAG_SCROLL_STEP: f32 = 12.0;
}

/// A page's preview and its card (viewer.md 「상태와 문구」 빌드하는 중, 「치수」 창 · 그리지 못한
/// 슬라이드).
pub mod preview {
    use egui::{Color32, Shadow};

    /// A preview whose picture is still being drawn: stripes of the palette's `page_pending`
    /// and `page_pending_stripe`, each 8 points across, at 135 degrees.
    pub const PENDING_WIDTH: f32 = 8.0;
    /// The card in the place of a page that could not be drawn (mockup `.vw-fail`): the space
    /// between its icon, title and reason, the title's and the reason's sizes, and its shadow.
    pub const FAILED_GAP: f32 = 10.0;
    pub const FAILED_TITLE: f32 = 16.0;
    pub const FAILED_REASON: f32 = 13.0;
    pub const FAILED_SHADOW: Shadow = Shadow {
        offset: [0, 1],
        blur: 4,
        spread: 0,
        color: Color32::from_black_alpha(64),
    };
}

/// Slide previews in the slide list and the slide sorter (viewer.md 「창 구성」, 「치수」 여러
/// 슬라이드).
pub mod slides {
    use egui::{Color32, Shadow};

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
    /// How opaque the plate under a hidden slide's eye mark is (viewer.md 「색」 숨긴 슬라이드
    /// 표시: 90 %).
    pub const HIDDEN_PLATE_OPACITY: f32 = 0.9;
    /// A slide number's text size under a preview (viewer.md 「치수」 여러 슬라이드 · 번호).
    pub const NUMBER_TEXT: f32 = 13.0;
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
    pub const LIST_HEADER_GAP: f32 =
        LIST_FIRST - super::list::SECTION_INSET - super::list::SECTION_HEIGHT;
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
    use egui::Color32;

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
    /// A tag's number.
    pub const TAG_INK: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
    /// A pane row's height, the width of its step column, the icons in it and the space
    /// between its parts.
    pub const ROW_HEIGHT: f32 = 28.0;
    pub const STEP_WIDTH: f32 = 28.0;
    pub const ROW_ICON: f32 = 16.0;
    pub const ROW_GAP: f32 = 6.0;
    /// The pane's row text.
    pub const ROW_TEXT: f32 = 12.5;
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
}

/// A folding section of a pane (the animation pane's 「효과 옵션」, 「타이밍」, 「트리거」).
pub mod fold {
    /// The header row's height, its left padding, the space between the chevron and the title
    /// and the title's size.
    pub const HEADER_HEIGHT: f32 = 26.0;
    pub const PAD: f32 = 8.0;
    pub const GAP: f32 = 6.0;
    pub const TITLE_TEXT: f32 = 12.5;
    /// The space above and below a body that has no padding of its own (the animation pane's
    /// `.vae-body`: 4 above, 6 below).
    pub const BODY_TOP: f32 = 4.0;
    pub const BODY_BOTTOM: f32 = 6.0;
}

/// The colour picker a colour menu's 「다른 색...」 opens (viewer.md 「치수」 색 선택, editor
/// mockup `colorPicker`, `.cp`): a saturation and brightness square beside a hue strip, the new
/// and the current colour, the hexadecimal and channel fields, the recent colours and the
/// buttons, in a popover's frame.
pub mod picker {
    use egui::{Color32, Margin, Vec2};

    /// The width inside the frame: the recent row of ten swatches
    /// ([`super::swatch::SIDE`] apart by [`super::swatch::GAP`]).
    pub const WIDTH: f32 = 272.0;
    /// The space between the frame and what it holds.
    pub const MARGIN: Margin = Margin::same(12);
    /// The square, the strip beside it and the gap between them.
    pub const SQUARE: Vec2 = Vec2::new(248.0, 160.0);
    pub const STRIP_WIDTH: f32 = 16.0;
    pub const GAP: f32 = 8.0;
    /// The space between the rows.
    pub const ROW_GAP: f32 = 10.0;
    /// The new and the current colour, side by side, each over its name by the gap.
    pub const SAMPLE: Vec2 = Vec2::new(56.0, 28.0);
    pub const LABEL_GAP: f32 = 2.0;
    /// The size of the samples' names.
    pub const LABEL_TEXT: f32 = 11.0;
    /// The hexadecimal field and each channel's.
    pub const HEX_WIDTH: f32 = 84.0;
    pub const CHANNEL_WIDTH: f32 = 44.0;
    /// The ring marking the colour on the square, and the bar marking the hue on the strip.
    pub const MARKER: f32 = 6.0;
    pub const BAR: f32 = 3.0;
    /// How much wider than the strip the bar is.
    pub const BAR_REACH: f32 = 4.0;
    /// The inside of the ring and the bar, white in both themes inside a dark border.
    pub const MARKER_FILL: Color32 = Color32::WHITE;
    /// The corners of the square, the strip and the samples.
    pub const RADIUS: u8 = 3;
    /// The pixels across the square's texture and down the strip's; the square's is made
    /// again only when the hue changes.
    pub const SQUARE_PIXELS: usize = 64;
    pub const STRIP_PIXELS: usize = 256;
    /// What an arrow key moves on the square (a share of saturation or brightness) and on the
    /// strip (degrees of hue).
    pub const KEY_STEP: f32 = 0.01;
    pub const HUE_STEP: f32 = 1.0;
}
