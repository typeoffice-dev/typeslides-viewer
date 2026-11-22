//! The catalogue of the look's widgets: each widget, the values that shape it, and the drawing
//! helper of the editor's UI mockup (`docs/design/mockup` there) that draws the same part, so
//! the mockup and the code draw the same parts. The gallery test draws every widget listed here
//! in its variants and states, and fails when a widget this module exports is missing.

/// One widget of the look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CatalogueEntry {
    /// The widget, as `widgets` exports it.
    pub widget: &'static str,
    /// The values a caller passes to shape it: its variants, states and answers.
    pub parts: &'static [&'static str],
    /// The mockup helper drawing the same part (`template.html` or `parts/*.js`), and its CSS
    /// class. A part the frames write inline names the class and says so.
    pub mockup: &'static str,
}

/// Every widget of the look.
pub const CATALOGUE: &[CatalogueEntry] = &[
    CatalogueEntry {
        widget: "Crumb",
        parts: &[],
        mockup: "「뷰어 · 설정 · 오픈 소스 라이선스」's .vw-crumb",
    },
    CatalogueEntry {
        widget: "AboutCard",
        parts: &[],
        mockup: "vwAbout (.vw-about, .vw-logo, .vw-ver, dl, .vw-acts2) in 「뷰어 · 설정 · 정보」 and ebAbout in 「파일과 문서 · 옵션 · 정보」",
    },
    CatalogueEntry {
        widget: "LicenseTable",
        parts: &["LicenseRow"],
        mockup: "「뷰어 · 설정 · 오픈 소스 라이선스」's .vw-lic",
    },
    CatalogueEntry {
        widget: "Drawer",
        parts: &["OverlayResponse"],
        mockup: "the phone's slide list drawer (parts/79-viewer-touch-phone.js) in 「뷰어 휴대폰 · 슬라이드 목록 서랍」",
    },
    CatalogueEntry {
        widget: "Sheet",
        parts: &["OverlayResponse"],
        mockup: "the phone's bottom sheet (parts/79-viewer-touch-phone.js) in 「뷰어 휴대폰 · 노트 시트」",
    },
    CatalogueEntry {
        widget: "VariantBar",
        parts: &["VariantAxis"],
        mockup: "vwVariantBar (parts/76-viewer.js, .vw-vbar, .vw-dd, .vw-vh) in 「뷰어 · 문서 변형」",
    },
    CatalogueEntry {
        widget: "TitleBar",
        parts: &["TitleBarResponse"],
        mockup: "titlebar (template.html, .titlebar, .qat, .doc-title) with viewer: 1",
    },
    CatalogueEntry {
        widget: "focus_ring",
        parts: &["focus_shown"],
        mockup: "the focus outline (template.html, .nav-find:focus: 2px accent outline)",
    },
    CatalogueEntry {
        widget: "ToolbarButton",
        parts: &[],
        mockup: "S (template.html, .sm) as viewerTool places it",
    },
    CatalogueEntry {
        widget: "Toolbar",
        parts: &[
            "ToolbarItem",
            "ToolbarCommand",
            "FindField",
            "FindSteps",
            "FindStep",
            "ToolbarResponse",
        ],
        mockup: "viewerTool (.vtool), 「뷰어 · 좁은 창」 and the stage frames 「뷰어 · 좁은 창 · …」 (parts/78-viewer-narrow-stages.js)",
    },
    CatalogueEntry {
        widget: "toolbar_separator",
        parts: &[],
        mockup: "viewerTool's .vsep",
    },
    CatalogueEntry {
        widget: "toolbar_frame",
        parts: &[],
        mockup: "viewerTool (.vtool)",
    },
    CatalogueEntry {
        widget: "key_card",
        parts: &[],
        mockup: "vwKeys (parts/70-viewer.js, .vw-kg, .vw-kg h4)",
    },
    CatalogueEntry {
        widget: "KeyRow",
        parts: &[],
        mockup: "vwKeys's rows (.vw-kg div)",
    },
    CatalogueEntry {
        widget: "KeyCap",
        parts: &[],
        mockup: "vwKeys's keys (.vw-kg kbd)",
    },
    CatalogueEntry {
        widget: "key_columns",
        parts: &[],
        mockup: "vwKeys's grid (.vw-ktab)",
    },
    CatalogueEntry {
        widget: "StatusSegment",
        parts: &["StatusState"],
        mockup: "statusbar's .seg and .vb, vwStatusInd (.vw-ind)",
    },
    CatalogueEntry {
        widget: "ZoomSlider",
        parts: &["ZoomNames", "ZoomAnswer"],
        mockup: "statusbar's .zoom (.track and its thumb)",
    },
    CatalogueEntry {
        widget: "status_group",
        parts: &[],
        mockup: "statusbar's view buttons (.status .seg holding its .vb)",
    },
    CatalogueEntry {
        widget: "status_bar_frame",
        parts: &[],
        mockup: "statusbar (.status)",
    },
    CatalogueEntry {
        widget: "MessageBar",
        parts: &["MessageKind", "MessageBarResponse"],
        mockup: "fxMsgbar (parts/00-features-shared.js, .msgbar)",
    },
    CatalogueEntry {
        widget: "Dialog",
        parts: &["DialogButton", "DialogResponse", "DialogKind"],
        mockup: ".scrim .dlg with .dh, .db and .df, written inline by each dialog frame",
    },
    CatalogueEntry {
        widget: "MenuItem",
        // A dimmed row tells its reason through why_disabled, as every dimmed control does.
        parts: &["MenuKind", "why_disabled"],
        mockup: ".popmenu div and .vw-ddm div; VW_MORE rows (.vw-menu div) for the dark menu",
    },
    CatalogueEntry {
        widget: "menu_frame",
        parts: &[],
        mockup: ".popmenu, .vw-ddm; .vw-menu for the dark menu",
    },
    CatalogueEntry {
        widget: "context_menu",
        parts: &["ContextRow"],
        mockup: ".vw-ddm of 「뷰어 · 요소 바로 가기 메뉴」",
    },
    CatalogueEntry {
        widget: "context_menu_items",
        parts: &["ContextItem"],
        mockup: ".dropmenu of 「리본과 창 · 도형 바로 가기 메뉴」: mi rows, hr lines and the › rows that open a submenu",
    },
    CatalogueEntry {
        widget: "light_submenu",
        parts: &[],
        mockup: "the .dropmenu a › row opens beside its menu: 「리본과 창 · 도형 바로 가기 메뉴」 and 「리본과 창 · 도형 서식 · 그라데이션」",
    },
    CatalogueEntry {
        widget: "menu_separator",
        parts: &[],
        mockup: "hr in .popmenu and in VW_MORE",
    },
    CatalogueEntry {
        widget: "menu_heading",
        parts: &[],
        mockup: "the group names of a list (.pn-ddh in parts/90-panels.js) in 「리본과 창 · 서식 창 · 재질 목록」",
    },
    CatalogueEntry {
        widget: "Button",
        parts: &[],
        mockup: ".pbtn and .pbtn.primary, as fxMsgbar and vwEmpty place them",
    },
    CatalogueEntry {
        widget: "button_row",
        parts: &[],
        mockup: ".vw-acts and .df, the rows of .pbtn",
    },
    CatalogueEntry {
        widget: "TextField",
        parts: &[],
        mockup: "vwFind (.vw-fi) and viewerTool's .find; masked: the 암호 field of 「뷰어 · 열기 암호 · 입력함」 (parts/76-viewer-opening.js, .vw-dlgf .vw-in); multiline: the description of 「리본과 창 · 도형 서식 · 대체 텍스트」 (parts/97-editor-shape-tab.js stAltPane, .st-field)",
    },
    CatalogueEntry {
        widget: "Checkbox",
        parts: &[],
        mockup: "Chk (template.html, .check), vwSetCheck",
    },
    CatalogueEntry {
        widget: "SettingRow",
        parts: &[],
        mockup: "vwSetRow (parts/70-viewer.js, .vw-sr) and, as `checkbox`, vwSetCheck (.vw-sr.vw-chk)",
    },
    CatalogueEntry {
        widget: "SettingGroup",
        parts: &[],
        mockup: "vwSetGroup (parts/70-viewer.js, .vw-sg, .vw-sg h4)",
    },
    CatalogueEntry {
        widget: "SideMenu",
        parts: &["SideMenuEntry", "SideMenuAnswer"],
        mockup: "vwSettings's .bs-menu (template.html .bs-menu, .bs-menu span, span.on, hr)",
    },
    CatalogueEntry {
        widget: "Dropdown",
        parts: &[],
        mockup: "inp with dd (template.html .inp.dd) opening the .vw-ddm list",
    },
    CatalogueEntry {
        widget: "Logo",
        parts: &["LogoError", "rasterize_logo"],
        mockup: "vwAbout's .vw-logo (ASSETS[\"slideglance-icon\"])",
    },
    CatalogueEntry {
        widget: "StartPage",
        parts: &["StartAction"],
        mockup: ".bs-page with h3 and .vw-openrow, written inline by 「뷰어 · 프레젠테이션 없음」",
    },
    CatalogueEntry {
        widget: "RecentList",
        parts: &["RecentEntry", "RecentKind", "RecentAction"],
        mockup: "recentList (template.html, .bs-list); its row menu is the .vw-ddm of 「뷰어 · 시작 쪽 · 새 창에서 열기」",
    },
    CatalogueEntry {
        widget: "info_page",
        parts: &["Columns"],
        mockup: ".bs-page as backstage places it",
    },
    CatalogueEntry {
        widget: "PageTitle",
        parts: &[],
        mockup: ".bs-page h3 (vwSettings, backstage)",
    },
    CatalogueEntry {
        widget: "info_page_with_side",
        parts: &["Columns"],
        mockup: ".bs-page with its summary column, as wide as --side-max",
    },
    CatalogueEntry {
        widget: "Label",
        parts: &["Tone"],
        mockup: "the frames' text spans: .vw-fc, .notes, .vw-nl",
    },
    CatalogueEntry {
        widget: "WarningLine",
        parts: &[],
        mockup: "the PDF dialog's warning line (parts/70-viewer.js, .vw-warnline) in 「뷰어 · PDF로 내보내기」",
    },
    CatalogueEntry {
        widget: "FoldSection",
        parts: &[],
        mockup: "the animation pane's folded sections (parts/79-viewer-animations-edit.js, .vae-fold)",
    },
    CatalogueEntry {
        widget: "Notice",
        parts: &[],
        mockup: "vwEmpty (parts/70-viewer.js, .vw-empty)",
    },
    CatalogueEntry {
        widget: "WindowLayout",
        parts: &["Surface", "Edge"],
        mockup: "vwWin (parts/70-viewer.js: .win, .body, .center)",
    },
    CatalogueEntry {
        widget: "rule",
        parts: &[],
        mockup: "the presenter view's .vw-hline and the panes' borders",
    },
    CatalogueEntry {
        widget: "scrolled",
        parts: &[],
        mockup: "a pane's overflow-y: auto, as .vw-notes and .notes scroll",
    },
    CatalogueEntry {
        widget: "scrolled_across",
        parts: &[],
        mockup: "the presenter view's slide strip (parts/70-viewer.js: .vw-strip, .vw-sbar)",
    },
    CatalogueEntry {
        widget: "Swatches",
        parts: &[],
        mockup: "vwSwatches (parts/70-viewer.js: .vw-sw, .vw-sw i.on)",
    },
    CatalogueEntry {
        widget: "ColorPicker",
        parts: &["PickerState", "PickerAnswer"],
        mockup: "colorPicker (parts/97-editor-colors.js: .cp, .cp-sq, .cp-hue, .cp-samples) in 「리본과 창 · 다른 색」",
    },
    CatalogueEntry {
        widget: "SectionedList",
        parts: &[
            "ListSection",
            "SectionName",
            "ListRow",
            "ListResponse",
            "ListDrag",
            "ListPlace",
            "HeaderMenu",
            "HeaderRows",
            "Renamed",
        ],
        mockup: "vwThumbs (.thumbs, .sect); the editor's slList (parts/94-editor-slides.js: .sl-drop, .sl-field)",
    },
    CatalogueEntry {
        widget: "MessageHost",
        parts: &["Bar", "BarAction", "BarOutcome"],
        mockup: "vwWin's o.top holding one fxMsgbar",
    },
    CatalogueEntry {
        widget: "DialogHost",
        parts: &["DialogSpec", "DialogOutcome"],
        mockup: "vwWin's o.extra holding one .scrim .dlg",
    },
    CatalogueEntry {
        widget: "PopoverHost",
        parts: &[],
        mockup: "vwWin's o.extra holding one .apop .vw-pop over its vwStatusInd",
    },
    CatalogueEntry {
        widget: "Report",
        parts: &["ReportSection", "ReportRow", "ReportAnswer"],
        mockup: ".vw-pop, .vw-poph, .vw-popr (with small), .vw-popf and its .lnk (70-viewer.js)",
    },
    CatalogueEntry {
        widget: "report_frame",
        parts: &[],
        mockup: ".vw-pop (70-viewer.js)",
    },
    CatalogueEntry {
        widget: "FailedSlide",
        parts: &[],
        mockup: "the failed slide's card (.vw-fail)",
    },
    CatalogueEntry {
        widget: "BuildFailure",
        parts: &["ErrorRow"],
        mockup: "vwEmpty with the list of errors (.vw-empty, .vw-diag)",
    },
    CatalogueEntry {
        widget: "EndScreen",
        parts: &[],
        mockup: "vwShow's end screen (.vw-endtxt)",
    },
    CatalogueEntry {
        widget: "ShowTools",
        parts: &[
            "ShowToolButton",
            "BarMetrics",
            "BarScale",
            "allocate_item",
            "named_extra",
        ],
        mockup: "vwCtl (.vw-ctl)",
    },
    CatalogueEntry {
        widget: "TriggerSpot",
        parts: &[],
        mockup: "none: a trigger shape draws as the slide draws it; PowerPoint shows the hand pointer over it",
    },
    CatalogueEntry {
        widget: "PresenterTool",
        parts: &[],
        mockup: "vwPresenter's .vw-tbar",
    },
    CatalogueEntry {
        widget: "PresenterButton",
        parts: &[],
        mockup: "vwPresenter's .vw-tools, .vw-timer svg, .vw-nav svg, .vw-fsz",
    },
    CatalogueEntry {
        widget: "PresenterText",
        parts: &[],
        mockup: "vwPresenter: .vw-timer, .vw-clock, .vw-nl, .vw-pos, .vw-paused, .vw-notes",
    },
    CatalogueEntry {
        widget: "PresenterProgress",
        parts: &[],
        mockup: "vwPresenter's .vw-prog",
    },
    CatalogueEntry {
        widget: "PresenterLine",
        parts: &[],
        mockup: "vwPresenter's .vw-vline, .vw-hline",
    },
    CatalogueEntry {
        widget: "NextEnd",
        parts: &[],
        mockup: "vwPresenter's .vw-next.vw-endn",
    },
    CatalogueEntry {
        widget: "StripTile",
        parts: &[],
        mockup: "vwPresenter's .vw-strip .vw-st2",
    },
    CatalogueEntry {
        widget: "hatch",
        parts: &[],
        mockup: "vwThumbs's pending preview (.vw-thumbs .vw-ph) and the strip's preview still drawn",
    },
    CatalogueEntry {
        widget: "CommandButton",
        parts: &["Place"],
        mockup: "vwPresenter's .vw-tbar, vwShow's step tools, statusbar .seg and .vb, .pbtn",
    },
    CatalogueEntry {
        widget: "MediaBar",
        parts: &["MediaBarNames", "MediaBarPress"],
        mockup: "vmBar (parts/75-viewer-media.js, .vm-bar, .vm-track, .vm-time) in 「뷰어 · 슬라이드 쇼 · 미디어 컨트롤」",
    },
    CatalogueEntry {
        widget: "CaptionLine",
        parts: &[],
        mockup: ".vm-cap (parts/75-viewer-media.js) in 「뷰어 · 슬라이드 쇼 · 자막」",
    },
    CatalogueEntry {
        widget: "ClickHighlight",
        parts: &[],
        mockup: "vmFlash (parts/75-viewer-media.js, .vm-flash) in 「뷰어 · 슬라이드 쇼 · 클릭 강조」",
    },
];
