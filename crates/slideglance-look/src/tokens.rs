//! The tokens of the look: colours, the content widths of an information page and the sizes
//! the widgets are drawn at, in screen points.
//!
//! Every value comes from the public viewer design (`slideglance-builder`
//! `docs/design/viewer.md` 「모양」) or, where that design names a widget without its numbers,
//! from the viewer frames of the editor's UI mockup (`slideglance-editor`
//! `docs/design/mockup`), which viewer.md names as the source of a value it calls 「목업」.
//! Each constant says which.

use egui::Color32;

/// `#E5E5E5`: the title bar, the toolbar and every window background that is not an
/// information page (viewer.md 「색」 크롬).
pub const CHROME: Color32 = Color32::from_rgb(0xE5, 0xE5, 0xE5);

/// `#F5F5F5`: the slide area, the slide sorter and the window with no presentation open
/// (viewer.md 「색」 작업 영역).
pub const WORKSPACE: Color32 = Color32::from_rgb(0xF5, 0xF5, 0xF5);

/// `#F3F3F3`: the status bar (viewer.md 「색」 상태 표시줄).
pub const STATUS: Color32 = Color32::from_rgb(0xF3, 0xF3, 0xF3);

/// `#B04024`: a chosen thumbnail's border, a chosen button, the find field's border, the
/// 「방금 바뀜」 badge and 「편집기에서 고치는 중」 (viewer.md 「색」 강조색).
pub const ACCENT: Color32 = Color32::from_rgb(0xB0, 0x40, 0x24);

/// `#F6E3DE`: the find field's focus ring and a chosen dropdown (viewer.md 「색」 강조색 연한
/// 바탕).
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(0xF6, 0xE3, 0xDE);

/// `#2F6FD8`: find highlights and badges, the font download progress (viewer.md 「색」 선택
/// 색).
pub const SELECT: Color32 = Color32::from_rgb(0x2F, 0x6F, 0xD8);

/// `#242424`: body text (viewer.md 「색」 글자).
pub const INK: Color32 = Color32::from_rgb(0x24, 0x24, 0x24);

/// `#5C5C5C`: secondary text (viewer.md 「색」 글자).
pub const INK_2: Color32 = Color32::from_rgb(0x5C, 0x5C, 0x5C);

/// `#9A9A9A`: faint text and icons, and disabled text (viewer.md 「색」 글자).
pub const INK_3: Color32 = Color32::from_rgb(0x9A, 0x9A, 0x9A);

/// `#FFFFFF`: the slide list and information pages (viewer.md 「색」 패널).
pub const PANEL: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);

/// `#FAFAFA`: panes and the variant bar (viewer.md 「색」 창).
pub const PANE: Color32 = Color32::from_rgb(0xFA, 0xFA, 0xFA);

/// `#D4D4D4`: borders between areas (viewer.md 「색」 선).
pub const LINE: Color32 = Color32::from_rgb(0xD4, 0xD4, 0xD4);

/// `#E2E2E2`: borders between table rows (viewer.md 「색」 선).
pub const LINE_SOFT: Color32 = Color32::from_rgb(0xE2, 0xE2, 0xE2);

/// `#D9D9D9`: a button under the pointer (viewer.md 「색」 포인터 아래).
pub const HOVER: Color32 = Color32::from_rgb(0xD9, 0xD9, 0xD9);

/// `#CFCFCF`: a button being pressed (viewer.md 「색」 누름).
pub const PRESSED: Color32 = Color32::from_rgb(0xCF, 0xCF, 0xCF);

/// `#D6D6D6`: a view button or status indicator that is on (viewer.md 「색」 보기 단추 켜짐).
pub const ON: Color32 = Color32::from_rgb(0xD6, 0xD6, 0xD6);

/// `#1F5FBF`: a link, as the 「정보」 of the breadcrumb above the license list (mockup
/// `.vw-crumb .lnk`).
pub const LINK: Color32 = Color32::from_rgb(0x1F, 0x5F, 0xBF);

/// `#C42B1C`: error icons and 「결과 없음」 (viewer.md 「색」 오류 빨강).
pub const ERROR: Color32 = Color32::from_rgb(0xC4, 0x2B, 0x1C);

/// `#D0D0D0`: the border of a popover or menu (viewer.md 「위젯」 팝오버와 메뉴).
pub const POPOVER_BORDER: Color32 = Color32::from_rgb(0xD0, 0xD0, 0xD0);

/// `#C8C8C8`: the border of a text field (viewer.md 「위젯」 글자 칸) and of a secondary
/// button (mockup `.pbtn`).
pub const FIELD_BORDER: Color32 = Color32::from_rgb(0xC8, 0xC8, 0xC8);

/// `#A8A8A8`: the border of an unchecked checkbox (mockup `.check i`).
pub const CHECK_BORDER: Color32 = Color32::from_rgb(0xA8, 0xA8, 0xA8);

/// `#EEF4FD`: the menu row under the pointer (mockup `.popmenu div.hov`).
pub const MENU_HOVER: Color32 = Color32::from_rgb(0xEE, 0xF4, 0xFD);

/// `#F3F3F3`: the recent list's row under the pointer (mockup `.bs-list .r.hov`).
pub const ROW_HOVER: Color32 = Color32::from_rgb(0xF3, 0xF3, 0xF3);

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

/// The colours of one kind of message bar (viewer.md 「색」 메시지 막대).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MessageColors {
    /// The bar's background.
    pub fill: Color32,
    /// Its border.
    pub border: Color32,
    /// Its text.
    pub text: Color32,
    /// Its icon.
    pub icon: Color32,
}

/// The information bar.
pub const MESSAGE_INFO: MessageColors = MessageColors {
    fill: Color32::from_rgb(0xEE, 0xF4, 0xFD),
    border: Color32::from_rgb(0xB9, 0xCF, 0xF3),
    text: Color32::from_rgb(0x1F, 0x3F, 0x78),
    icon: Color32::from_rgb(0x2F, 0x6F, 0xD8),
};

/// The warning bar.
pub const MESSAGE_WARNING: MessageColors = MessageColors {
    fill: Color32::from_rgb(0xFF, 0xF7, 0xE0),
    border: Color32::from_rgb(0xF0, 0xD4, 0x8A),
    text: Color32::from_rgb(0x6B, 0x4E, 0x00),
    icon: Color32::from_rgb(0xB8, 0x86, 0x0B),
};

/// The error bar.
pub const MESSAGE_ERROR: MessageColors = MessageColors {
    fill: Color32::from_rgb(0xFD, 0xEC, 0xEA),
    border: Color32::from_rgb(0xF1, 0xB0, 0xA8),
    text: Color32::from_rgb(0x7A, 0x1A, 0x12),
    icon: Color32::from_rgb(0xC4, 0x2B, 0x1C),
};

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
    /// The dark menu's row names (viewer.md 「치수」 발표자 보기 · 메뉴).
    pub const DARK_MENU: f32 = 20.0;
    /// The dark menu's shortcuts (viewer.md 「치수」 발표자 보기 · 메뉴).
    pub const DARK_MENU_SHORTCUT: f32 = 18.0;
    /// A light menu row's shortcut (mockup `.popmenu small`).
    pub const MENU_SHORTCUT: f32 = 10.5;
}

/// `#FFFFFF`: text and icons on the accent colour (viewer.md 「위젯」 주 단추: 흰 글자) and a
/// checked checkbox's mark.
pub const ON_ACCENT: Color32 = Color32::WHITE;

/// The width of every line and border the widgets draw.
pub const LINE_WIDTH: f32 = 1.0;

/// How much of the selection colour a text selection is drawn in: the find highlight's 22 %
/// (viewer.md 「치수」 찾기).
pub const SELECTION_OPACITY: f32 = 0.22;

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
}

/// Menu rows (mockup `.vw-ddm div`, `.popmenu hr`, `.vw-menu div`, `.vw-menu hr`; the dark
/// menu's numbers are viewer.md 「치수」 발표자 보기 · 메뉴).
pub mod menu {
    use egui::{Color32, Margin, Shadow};

    /// A light row's space at its ends and above and below its text.
    pub const LIGHT_PADDING: (f32, f32) = (14.0, 6.0);
    /// A light menu's narrowest width (mockup `.vw-ddm`).
    pub const LIGHT_MIN_WIDTH: f32 = 170.0;
    /// The space above and below a light separator (mockup `.popmenu hr`).
    pub const LIGHT_SEPARATOR_MARGIN: f32 = 4.0;
    /// A dark row's space at its ends and above and below its text (viewer.md: 9 x 22).
    pub const DARK_PADDING: (f32, f32) = (22.0, 9.0);
    /// A dark menu's narrowest width (viewer.md: 330 or more).
    pub const DARK_MIN_WIDTH: f32 = 330.0;
    /// The dark menu's corner radius (viewer.md).
    pub const DARK_RADIUS: u8 = 10;
    /// The space above and below a dark separator (mockup `.vw-menu hr`).
    pub const DARK_SEPARATOR_MARGIN: f32 = 6.0;
    /// The space above and below the dark menu's rows (mockup `.vw-menu`).
    pub const DARK_MARGIN: Margin = Margin::symmetric(0, 8);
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
    /// The space between the title bar's buttons and the presentation's name, and between the
    /// name's icon, the name and its state (mockup `.titlebar` gap 10, `.doc-title` gap 6).
    pub const TITLE_GAP: f32 = 6.0;
    /// The slide list's width (viewer.md 「치수」 창 · 슬라이드 목록).
    pub const SLIDE_LIST_WIDTH: f32 = 252.0;
    /// The comments pane's width (viewer.md 「창 구성」 메모 창).
    pub const COMMENTS_WIDTH: f32 = 300.0;
    /// The speaker notes pane's height before it is dragged (viewer.md 「치수」 창 · 발표자 노트 창,
    /// 923~972).
    pub const NOTES_HEIGHT: f32 = 49.0;
    /// The smallest window the apps open (the mockup's 「뷰어 · 작은 창의 시작 쪽」, 800 × 600).
    pub const MIN_WINDOW: [f32; 2] = [800.0, 600.0];
}

/// The status bar (viewer.md 「창 구성」; mockup `.status`, `.status .seg`, `.status .vb`).
pub mod status {
    use egui::Margin;

    /// The bar's height (viewer.md 「창 구성」 상태 표시줄, 973~1000).
    pub const STATUS_BAR_HEIGHT: f32 = 27.0;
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
    use egui::Color32;

    /// The space between its parts.
    pub const GAP: f32 = 6.0;
    /// The track: 100 x 3, `#B8B8B8`, rounded.
    pub const TRACK_WIDTH: f32 = 100.0;
    pub const TRACK_HEIGHT: f32 = 3.0;
    pub const TRACK_RADIUS: u8 = 2;
    pub const TRACK: Color32 = Color32::from_rgb(0xB8, 0xB8, 0xB8);
    /// The thumb: a 13 point white circle with a `#A0A0A0` border.
    pub const THUMB: f32 = 13.0;
    pub const THUMB_BORDER: Color32 = Color32::from_rgb(0xA0, 0xA0, 0xA0);
    /// 「−」 and 「+」: the corner of their pointer-over fill (each is as wide as its glyph).
    pub const SIGN_RADIUS: u8 = 4;
}

/// The keyboard shortcuts sheet (viewer.md 「치수」 키보드 바로 가기; mockup `.vw-ktab`, `.vw-kg`,
/// `.vw-kg h4`, `.vw-kg div`, `.vw-kg kbd`).
pub mod keys {
    use egui::Color32;

    /// The space between two cards side by side.
    pub const CARD_GAP: f32 = 14.0;
    /// A card's border, `#E0E0E0`, its corner and the space inside it (12 at its sides, 8 above
    /// and below).
    pub const CARD_BORDER: Color32 = Color32::from_rgb(0xE0, 0xE0, 0xE0);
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
    pub const ROW_LINE: Color32 = Color32::from_rgb(0xF3, 0xF3, 0xF3);
    /// A key cap: 11.5 text, `#F1F1F1` with a `#D6D6D6` border, a corner of 4 and 5 at its
    /// sides.
    pub const CAP_TEXT: f32 = 11.5;
    pub const CAP_FILL: Color32 = Color32::from_rgb(0xF1, 0xF1, 0xF1);
    pub const CAP_BORDER: Color32 = Color32::from_rgb(0xD6, 0xD6, 0xD6);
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

/// The message bar (mockup `.msgbar`).
pub mod message {
    /// Space at the bar's ends and above and below its content.
    pub const PADDING: (f32, f32) = (14.0, 7.0);
    /// Space between the icon, the text, the buttons and the close button.
    pub const GAP: f32 = 10.0;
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
    /// Its height (viewer.md).
    pub const HEIGHT: f32 = 26.0;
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

/// The backstage menu on the left of the settings page and of the editor's 파일 tab (mockup
/// `.bs-menu`, `.bs-menu span`, `.bs-menu span.on`, `.bs-menu hr`). viewer.md gives no number for
/// it; every value is the mockup's.
pub mod backstage {
    use egui::Color32;

    /// The menu's width and fill (`#F0F0F0`).
    pub const MENU_WIDTH: f32 = 200.0;
    pub const MENU_FILL: Color32 = Color32::from_rgb(0xF0, 0xF0, 0xF0);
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
    /// A separator's colour (`#D6D6D6`), and the space above and below it and at its ends.
    pub const SEPARATOR: Color32 = Color32::from_rgb(0xD6, 0xD6, 0xD6);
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

/// An empty area's notice (mockup `.vw-empty`): the space between its title and its hint.
pub const NOTICE_GAP: f32 = 12.0;

/// A notice's progress bar under its hint (viewer.md 「치수」 창 진행 막대; mockup `.vw-prog`):
/// its size, its corner radius, the space above it, its track and its fill.
pub mod progress {
    use std::time::Duration;

    use egui::Color32;

    pub const WIDTH: f32 = 320.0;
    pub const HEIGHT: f32 = 6.0;
    pub const RADIUS: u8 = 3;
    pub const GAP: f32 = 12.0;
    pub const TRACK: Color32 = Color32::from_rgb(0xDE, 0xDE, 0xDE);
    pub const FILL: Color32 = super::INK_2;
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
    use egui::Color32;

    /// `#000000`: the slide show around its slide, its end screen, and what the reading view
    /// leaves around the slide (viewer.md 「치수」 읽기용 보기 · 슬라이드).
    pub const BLACK: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
    /// `#191919`: the presenter view's background (viewer.md 「치수」 발표자 보기).
    pub const PRESENTER: Color32 = Color32::from_rgb(0x19, 0x19, 0x19);
    /// `#A3A3A3`: the presenter view's text and the show's end screen text (viewer.md 「치수」
    /// 발표자 보기, 슬라이드 쇼 · 끝 화면 문구).
    pub const TEXT: Color32 = Color32::from_rgb(0xA3, 0xA3, 0xA3);
    /// `#303030`: the presenter view's separators (viewer.md 「치수」 발표자 보기).
    pub const LINE: Color32 = Color32::from_rgb(0x30, 0x30, 0x30);
    /// The show's end screen text: 28 points, 64 points from the top (viewer.md 「치수」 슬라이드
    /// 쇼 · 끝 화면 문구).
    pub const END_TEXT: f32 = 28.0;
    pub const END_TOP: f32 = 64.0;
    /// The presenter view's elapsed time: 28 points in `#999999` (viewer.md 「치수」 발표자 보기 ·
    /// 경과 시간).
    pub const CLOCK_TEXT: f32 = 28.0;
    pub const CLOCK: Color32 = Color32::from_rgb(0x99, 0x99, 0x99);
    /// `#B5B5B5`: the names and icons of the presenter view's top tools (viewer.md 「치수」 발표자
    /// 보기 · 위 도구).
    pub const TOOL_TEXT: Color32 = Color32::from_rgb(0xB5, 0xB5, 0xB5);
    /// White at 16 % (premultiplied): a tool under the pointer on the dark surfaces (viewer.md 「치수」 슬라이드
    /// 쇼 · 쇼 도구 막대).
    pub const TOOL_HOVER: Color32 = Color32::from_rgba_premultiplied(41, 41, 41, 41);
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
    /// A tools bar button's icon and name in white, the hover under it rounded 8 (mockup
    /// `.vw-ctl span`); a named button (「쇼 마침」) puts its 14 point name 8 points after its icon,
    /// 10 points inside its left end and 14 inside its right (mockup `.vw-ctl span.vk-lab`).
    pub const TOOLS_INK: Color32 = Color32::WHITE;
    pub const TOOLS_HOVER_RADIUS: u8 = 8;
    pub const TOOLS_TEXT: f32 = 14.0;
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
    /// The reading view's bar in the band under its slide: 34 high (the band PowerPoint leaves
    /// under a 16:9 slide in a 1600 x 1000 window), 12 from the window's sides, its buttons and
    /// text 4 apart (viewer.md 「치수」 읽기용 보기 · 읽기 막대).
    pub const READING_BAR_HEIGHT: f32 = 34.0;
    pub const READING_BAR_MARGIN: i8 = 12;
    pub const READING_BAR_GAP: f32 = 4.0;
    /// The reading view's title bar: 32 high in `#FFFFFF`, its title in `#595959` starting
    /// 3.5 right of the window buttons' room (viewer.md 「치수」 읽기용 보기 · 제목 표시줄; the
    /// capture's title starts at 85.5 in a window whose buttons take 82).
    pub const READING_TITLE_HEIGHT: f32 = 32.0;
    pub const READING_TITLE_FILL: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
    pub const READING_TITLE_INK: Color32 = Color32::from_rgb(0x59, 0x59, 0x59);
    pub const READING_TITLE_GAP: f32 = 3.5;
}

/// Touch input (viewer.md 「터치 치수」): what a widget is given in place of 「치수」 when the main
/// input is touch, and the distances that tell a swipe from a press.
pub mod touch {
    /// The least width and height of anything pressed, and the space between two of them.
    pub const TARGET: f32 = 44.0;
    pub const GAP: f32 = 8.0;
    /// A swipe moves at least 32 points, at least twice as far along its direction as across
    /// it, and starts more than 16 points inside the screen's edge.
    pub const SWIPE: f32 = 32.0;
    pub const SWIPE_RATIO: f32 = 2.0;
    pub const EDGE: f32 = 16.0;
}

/// Slide previews in the slide list and the slide sorter (viewer.md 「창 구성」, 「치수」 여러
/// 슬라이드).
pub mod slides {
    use egui::Color32;

    /// `#D0D0D0`: a preview's 1 point border (viewer.md 「치수」 여러 슬라이드 · 미리 보기).
    pub const BORDER: Color32 = Color32::from_rgb(0xD0, 0xD0, 0xD0);
    /// The accent border outside the chosen preview, 3 points (viewer.md 「치수」 여러 슬라이드
    /// · 미리 보기).
    pub const CHOSEN_WIDTH: f32 = 3.0;
    /// A preview whose picture is still being drawn: stripes of `#F2F2F2` and `#E9E9E9`, each
    /// 8 points across, at 135 degrees (viewer.md 「상태와 문구」 빌드하는 중).
    pub const PENDING: Color32 = Color32::from_rgb(0xF2, 0xF2, 0xF2);
    pub const PENDING_STRIPE: Color32 = Color32::from_rgb(0xE9, 0xE9, 0xE9);
    pub const PENDING_WIDTH: f32 = 8.0;
    /// The space a slide fitted to the normal view's slide area (「창에 맞춤」) leaves on every
    /// side of it (viewer.md 「치수」 창 · 슬라이드 영역).
    pub const FIT_MARGIN: f32 = 28.0;
    /// How opaque a hidden slide's preview is drawn (viewer.md 「창 구성」: 45 %).
    pub const HIDDEN_OPACITY: f32 = 0.45;
    /// `#212121`: a section header's and a slide number's text (viewer.md 「치수」 여러 슬라이드).
    pub const LABEL: Color32 = Color32::from_rgb(0x21, 0x21, 0x21);
    /// A section header's text size (viewer.md 「치수」 여러 슬라이드 · 섹션 머리글).
    pub const SECTION_TEXT: f32 = 12.0;
    /// A slide number's text size under a preview (viewer.md 「치수」 여러 슬라이드 · 번호).
    pub const NUMBER_TEXT: f32 = 13.0;
    /// The space between a preview and its number below it (viewer.md 「치수」 여러 슬라이드 ·
    /// 번호: 미리 보기 아래 12).
    pub const NUMBER_GAP: f32 = 12.0;
    /// A section header's height and the space before its text (viewer.md 「치수」 여러
    /// 슬라이드 · 섹션 머리글: 왼쪽 6, 위 6).
    pub const SECTION_HEIGHT: f32 = 24.0;
    pub const SECTION_INSET: f32 = 6.0;
    /// Where the sorter's first row stands: 40 from the workspace's top (viewer.md 「치수」 여러
    /// 슬라이드 · 미리 보기).
    pub const SORTER_TOP: f32 = 40.0;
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
