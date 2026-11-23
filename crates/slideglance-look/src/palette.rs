//! The colours of the look, one set for each theme: [`LIGHT`] and [`DARK`]. A widget reads the
//! set of the theme its context draws in ([`colors`]), never a set by name, so a theme switch
//! repaints every widget in the other set with no widget knowing of themes.
//!
//! Every value comes from the public viewer design (`slideglance-builder`
//! `docs/design/viewer.md` 「색」, whose rows give the light and the dark value side by side) or,
//! where that design names a widget without its colour, from the viewer frames of the editor's
//! UI mockup (`slideglance-editor` `docs/design/mockup`). Each field says which.
//!
//! The colours that do not follow the theme stay constants of [`tokens`](crate::tokens): the
//! slide show, the presenter view and their dark menu are drawn dark in both themes, as
//! PowerPoint draws them, and a dialog's backdrop and a popover's shadow are black at a share.

use egui::{Color32, Context, Theme, Ui};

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

/// The colours of one theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    /// The title bar, the toolbar and every window background that is not an information page
    /// (viewer.md 「색」 크롬).
    pub chrome: Color32,
    /// The slide area, the slide sorter and the window with no presentation open (viewer.md
    /// 「색」 작업 영역).
    pub workspace: Color32,
    /// The status bar (viewer.md 「색」 상태 표시줄).
    pub status: Color32,
    /// A chosen thumbnail's border, a chosen button, the find field's border, the 「방금 바뀜」
    /// badge and 「편집기에서 고치는 중」 (viewer.md 「색」 강조색).
    pub accent: Color32,
    /// The find field's focus ring and a chosen dropdown (viewer.md 「색」 강조색 연한 바탕).
    pub accent_soft: Color32,
    /// Text and icons on the accent colour and a checked checkbox's mark (viewer.md 「색」 강조색
    /// 위 글자).
    pub on_accent: Color32,
    /// Find highlights and badges, the font download progress (viewer.md 「색」 선택 색).
    pub select: Color32,
    /// Body text (viewer.md 「색」 글자).
    pub ink: Color32,
    /// Secondary text (viewer.md 「색」 글자).
    pub ink_2: Color32,
    /// Faint text and icons, and disabled text (viewer.md 「색」 글자).
    pub ink_3: Color32,
    /// The words of the speaker notes pane, whatever colour the notes state (viewer.md 「색」
    /// 노트 글자).
    pub notes_ink: Color32,
    /// The slide list and information pages (viewer.md 「색」 패널 · 창).
    pub panel: Color32,
    /// Panes and the variant bar (viewer.md 「색」 패널 · 창).
    pub pane: Color32,
    /// Borders between areas (viewer.md 「색」 선).
    pub line: Color32,
    /// Borders between table rows (viewer.md 「색」 선).
    pub line_soft: Color32,
    /// A button under the pointer (viewer.md 「색」 포인터 아래 · 누름).
    pub hover: Color32,
    /// A button being pressed (viewer.md 「색」 포인터 아래 · 누름).
    pub pressed: Color32,
    /// A view button or status indicator that is on, and its text and icon (viewer.md 「색」
    /// 보기 단추 켜짐).
    pub on: Color32,
    pub on_ink: Color32,
    /// A link, as the 「정보」 of the breadcrumb above the license list (viewer.md 「색」 링크;
    /// mockup `.vw-crumb .lnk`).
    pub link: Color32,
    /// The title bar's command search: its magnifier and its hint, on no ground and no border
    /// (viewer.md 「색」 제목 표시줄 검색).
    pub search_ink: Color32,
    /// Error icons and 「결과 없음」 (viewer.md 「색」 오류 빨강).
    pub error: Color32,
    /// The mark of a font group fetched (viewer.md 「색」 확인 초록).
    pub ok: Color32,
    /// The border of a popover or menu (viewer.md 「색」 테두리).
    pub popover_border: Color32,
    /// The border of a text field and of a secondary button (viewer.md 「색」 테두리).
    pub field_border: Color32,
    /// The border of a field that cannot be used (viewer.md 「색」 흐린 글자 칸 테두리).
    pub field_border_off: Color32,
    /// The border of an unchecked checkbox (viewer.md 「색」 테두리).
    pub check_border: Color32,
    /// The menu row under the pointer (viewer.md 「색」 행 포인터 아래).
    pub menu_hover: Color32,
    /// The recent list's and the license table's row under the pointer (viewer.md 「색」 행
    /// 포인터 아래).
    pub row_hover: Color32,
    /// The information bar (viewer.md 「색」 메시지 막대 정보).
    pub message_info: MessageColors,
    /// The warning bar (viewer.md 「색」 메시지 막대 경고).
    pub message_warning: MessageColors,
    /// The error bar (viewer.md 「색」 메시지 막대 오류).
    pub message_error: MessageColors,
    /// The zoom slider's track and its thumb's border (viewer.md 「색」 확대/축소 막대).
    pub zoom_track: Color32,
    pub zoom_thumb_border: Color32,
    /// The shortcut sheet: a card's border, the line under a row, a key cap's fill and border
    /// (viewer.md 「색」 단축키 표).
    pub keys_card_border: Color32,
    pub keys_row_line: Color32,
    pub keys_cap_fill: Color32,
    pub keys_cap_border: Color32,
    /// The backstage menu's fill and its separators (viewer.md 「색」 왼쪽 메뉴).
    pub menu_fill: Color32,
    pub menu_separator: Color32,
    /// A notice's progress bar: its track and its fill (viewer.md 「색」 진행 막대).
    pub progress_track: Color32,
    pub progress_fill: Color32,
    /// The reading view's title bar and its title (viewer.md 「색」 읽기용 보기 제목).
    pub reading_title_fill: Color32,
    pub reading_title_ink: Color32,
    /// A preview's border, the hatching of a preview being drawn (fill and stripe), and a
    /// section header's and a slide number's text (viewer.md 「색」 미리 보기).
    pub slide_border: Color32,
    pub slide_pending: Color32,
    pub slide_pending_stripe: Color32,
    pub slide_label: Color32,
    /// The plate under a hidden slide's eye mark (viewer.md 「색」 숨긴 슬라이드 표시).
    pub hidden_plate: Color32,
    /// A zoomed slide's scroll bars (viewer.md 「색」 스크롤 막대).
    pub scroll_thumb: Color32,
}

/// A colour that is a widget's value, not the theme's (the colour a picker holds), from its red,
/// green and blue.
#[must_use]
pub const fn value_color([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

const fn rgb(hex: u32) -> Color32 {
    // A `#RRGGBB` value: each byte is taken from its place, so the cast keeps it whole.
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// The light theme: the colours measured from PowerPoint for Mac in the light appearance and
/// the mockup's.
pub const LIGHT: Palette = Palette {
    chrome: rgb(0xE5E5E5),
    workspace: rgb(0xF5F5F5),
    status: rgb(0xF3F3F3),
    accent: rgb(0xB04024),
    accent_soft: rgb(0xF6E3DE),
    on_accent: rgb(0xFFFFFF),
    select: rgb(0x2F6FD8),
    ink: rgb(0x242424),
    ink_2: rgb(0x5C5C5C),
    ink_3: rgb(0x9A9A9A),
    notes_ink: rgb(0x000000),
    panel: rgb(0xFFFFFF),
    pane: rgb(0xFAFAFA),
    line: rgb(0xD4D4D4),
    line_soft: rgb(0xE2E2E2),
    hover: rgb(0xD9D9D9),
    pressed: rgb(0xCFCFCF),
    on: rgb(0xD6D6D6),
    on_ink: rgb(0x5C5C5C),
    link: rgb(0x1F5FBF),
    search_ink: rgb(0x7A7A7A),
    error: rgb(0xC42B1C),
    ok: rgb(0x107C10),
    popover_border: rgb(0xD0D0D0),
    field_border: rgb(0xCCCCCC),
    field_border_off: rgb(0xDEDEDE),
    check_border: rgb(0xA8A8A8),
    menu_hover: rgb(0xEEF4FD),
    row_hover: rgb(0xF3F3F3),
    message_info: MessageColors {
        fill: rgb(0xEEF4FD),
        border: rgb(0xB9CFF3),
        text: rgb(0x1F3F78),
        icon: rgb(0x2F6FD8),
    },
    message_warning: MessageColors {
        fill: rgb(0xFFF7E0),
        border: rgb(0xF0D48A),
        text: rgb(0x6B4E00),
        icon: rgb(0xB8860B),
    },
    message_error: MessageColors {
        fill: rgb(0xFDECEA),
        border: rgb(0xF1B0A8),
        text: rgb(0x7A1A12),
        icon: rgb(0xC42B1C),
    },
    zoom_track: rgb(0xB8B8B8),
    zoom_thumb_border: rgb(0xA0A0A0),
    keys_card_border: rgb(0xE0E0E0),
    keys_row_line: rgb(0xF3F3F3),
    keys_cap_fill: rgb(0xF1F1F1),
    keys_cap_border: rgb(0xD6D6D6),
    menu_fill: rgb(0xF0F0F0),
    menu_separator: rgb(0xD6D6D6),
    progress_track: rgb(0xDEDEDE),
    progress_fill: rgb(0x5C5C5C),
    reading_title_fill: rgb(0xFFFFFF),
    reading_title_ink: rgb(0x595959),
    slide_border: rgb(0xD0D0D0),
    slide_pending: rgb(0xF2F2F2),
    slide_pending_stripe: rgb(0xE9E9E9),
    slide_label: rgb(0x212121),
    hidden_plate: rgb(0xFFFFFF),
    scroll_thumb: rgb(0xC9C9C9),
};

/// The dark theme: the colours measured from PowerPoint for Mac in the dark appearance where a
/// capture shows them, and the design's where it does not.
pub const DARK: Palette = Palette {
    chrome: rgb(0x212121),
    workspace: rgb(0x2D2D2D),
    status: rgb(0x2C2C2C),
    accent: rgb(0xD8745F),
    accent_soft: rgb(0x4A2B23),
    on_accent: rgb(0x212121),
    select: rgb(0x5B9BF0),
    ink: rgb(0xFFFFFF),
    ink_2: rgb(0xA7A6A6),
    ink_3: rgb(0x929392),
    notes_ink: rgb(0xFFFFFF),
    panel: rgb(0x303030),
    pane: rgb(0x2A2A2A),
    line: rgb(0x000000),
    line_soft: rgb(0x3C3C3C),
    hover: rgb(0x3D3D3D),
    pressed: rgb(0x4A4A4A),
    on: rgb(0x626262),
    on_ink: rgb(0xFFFFFF),
    link: rgb(0x7AAEF5),
    search_ink: rgb(0x929392),
    error: rgb(0xFF6B5B),
    ok: rgb(0x6CCB5F),
    popover_border: rgb(0x4A4A4A),
    field_border: rgb(0x5A5A5A),
    field_border_off: rgb(0x3C3C3C),
    check_border: rgb(0x7A7A7A),
    menu_hover: rgb(0x2D3B52),
    row_hover: rgb(0x383838),
    message_info: MessageColors {
        fill: rgb(0x1E2A3D),
        border: rgb(0x34507E),
        text: rgb(0xCFE0FB),
        icon: rgb(0x5B9BF0),
    },
    message_warning: MessageColors {
        fill: rgb(0x3A3115),
        border: rgb(0x6E5A1E),
        text: rgb(0xF5DE9A),
        icon: rgb(0xE0B23A),
    },
    message_error: MessageColors {
        fill: rgb(0x3D1F1C),
        border: rgb(0x7E3730),
        text: rgb(0xF8C9C3),
        icon: rgb(0xFF6B5B),
    },
    zoom_track: rgb(0x6A6A6A),
    zoom_thumb_border: rgb(0x8A8A8A),
    keys_card_border: rgb(0x3C3C3C),
    keys_row_line: rgb(0x383838),
    keys_cap_fill: rgb(0x3A3A3A),
    keys_cap_border: rgb(0x555555),
    menu_fill: rgb(0x262626),
    menu_separator: rgb(0x3C3C3C),
    progress_track: rgb(0x454545),
    progress_fill: rgb(0xA7A6A6),
    reading_title_fill: rgb(0x212121),
    reading_title_ink: rgb(0xA7A6A6),
    slide_border: rgb(0x4A4A4A),
    slide_pending: rgb(0x3A3A3A),
    slide_pending_stripe: rgb(0x333333),
    slide_label: rgb(0xFFFFFF),
    hidden_plate: rgb(0x2B2B2B),
    scroll_thumb: rgb(0x5A5A5A),
};

impl Palette {
    /// The palette of `theme`.
    #[must_use]
    pub const fn of(theme: Theme) -> &'static Palette {
        match theme {
            Theme::Light => &LIGHT,
            Theme::Dark => &DARK,
        }
    }
}

/// The palette of the theme `ui` draws in.
#[must_use]
pub fn colors(ui: &Ui) -> &'static Palette {
    colors_of(ui.ctx())
}

/// The palette of the theme `ctx` draws in.
#[must_use]
pub fn colors_of(ctx: &Context) -> &'static Palette {
    Palette::of(ctx.theme())
}
