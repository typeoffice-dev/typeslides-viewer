//! The normal view: the toolbar and the status bar (each laid out by the command table), the
//! slide list and the slide, and the find across the slides.

use crate::App;

use egui::{Response, Ui};
use slideglance_panels::tokens::slides::FIT_MARGIN;
use typecore_l10n::Args;
use typecore_look::Icon;
use typecore_look::form::Form;
use typecore_look::palette::colors_of;
use typecore_look::tokens::touch;
use typecore_look::widgets::{Notice, Report, StatusSegment, StatusState, report_frame};

use crate::commands::Command;
use crate::hosts::StatusPopover;
use crate::keys;

/// What a toolbar button means: a command of the table, or the phone find bar's 「닫기」.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pressed {
    Command(Command),
    CloseFind,
}

/// Where the slide list stands (viewer.md 「너비 등급과 터치 배치」 슬라이드 목록).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ListPlace {
    /// Left of the slide: landscape and not narrow.
    Side,
    /// A strip under the slide: portrait or narrow.
    Strip,
    /// A drawer from the left, opened from 「슬라이드 n/N」: a phone held landscape.
    Drawer,
    /// Folded away while the phone's find bar is open.
    Folded,
}

/// Where the speaker notes stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NotesPlace {
    /// The pane under the slide, as high as its handle leaves it.
    Pane,
    /// Under the strip, the height the slide fitted to the width leaves (portrait).
    Rest,
    /// A sheet from the bottom, opened from 「노트」: a phone held landscape.
    Sheet,
    /// Folded away while the phone's find bar is open, the results list in its place.
    Results,
    /// Folded away while the on-screen keyboard leaves the slide area too little height.
    Folded,
}

/// The normal view's layout in a form: the list's and the notes' places, whether the status
/// bar stands, and the space 「창에 맞춤」 keeps around the slide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Placement {
    pub list: ListPlace,
    pub notes: NotesPlace,
    pub status: bool,
    pub margin: f32,
}

impl Placement {
    /// The layout of the form `form`, with the phone's find bar open when `finding`: the strip,
    /// the notes and the status bar fold away and the results stand under the slide
    /// (viewer.md 「휴대폰 등급」 찾기).
    pub(crate) fn with_find(form: Form, finding: bool) -> Placement {
        let place = Placement::of(form);
        match form.phone && finding {
            true => Placement {
                list: ListPlace::Folded,
                notes: NotesPlace::Results,
                status: false,
                margin: place.margin,
            },
            false => place,
        }
    }

    pub(crate) fn of(form: Form) -> Placement {
        // A pointer window keeps the list at its left and the notes pane under the slide.
        if !form.touch() {
            return Placement {
                list: ListPlace::Side,
                notes: NotesPlace::Pane,
                status: true,
                margin: FIT_MARGIN,
            };
        }
        let margin = match form.phone {
            true => touch::PHONE_SLIDE_MARGIN,
            false => FIT_MARGIN,
        };
        if form.phone && !form.portrait() {
            return Placement {
                list: ListPlace::Drawer,
                notes: NotesPlace::Sheet,
                status: false,
                margin,
            };
        }
        let list = match form.portrait() || form.narrow() {
            true => ListPlace::Strip,
            false => ListPlace::Side,
        };
        let notes = match form.portrait() {
            true => NotesPlace::Rest,
            false => NotesPlace::Pane,
        };
        Placement {
            list,
            notes,
            status: true,
            margin,
        }
    }
}

impl App {
    /// The normal view's layout in this window's form.
    /// `find_bar` says the product's find bar is open, which the phone shows in the toolbar's
    /// place.
    pub(crate) fn placement(&self, find_bar: bool) -> Placement {
        let mut place = Placement::with_find(self.form(), find_bar);
        // The on-screen keyboard shortens the window below the layout viewport: the notes
        // fold until it goes down (viewer.md 「너비 등급과 터치 배치」 발표자 노트 창).
        if self.keyboard_up() && matches!(place.notes, NotesPlace::Pane | NotesPlace::Rest) {
            place.notes = NotesPlace::Folded;
        }
        place
    }

    /// An indicator as this form shows it: its icon alone in the narrow class, whole elsewhere
    /// (the phone writes its sentence too).
    pub(crate) fn indicator<'a>(&self, segment: StatusSegment<'a>) -> StatusSegment<'a> {
        let form = self.form();
        match form.narrow() && !form.phone {
            true => segment.icon_only(),
            false => segment,
        }
    }

    /// 「이 컴퓨터의 글꼴 n」 while a slide drawn so far was drawn in a font installed on the
    /// machine, on while its popover is open; its response, which the popover opens from.
    pub(crate) fn installed_indicator(&self, ui: &mut Ui) -> Option<Response> {
        self.shown.as_ref()?;
        let count = self.font_report.installed.len();
        if count == 0 {
            return None;
        }
        let text = self.l10n.text_with(
            keys::VIEWER_STATUS_FONTS_INSTALLED,
            &Args::new().number("count", count as f64),
        );
        let state = match self.hosts.popovers.is_open(&StatusPopover::Installed) {
            true => StatusState::On,
            false => StatusState::Plain,
        };
        Some(
            ui.add(
                self.indicator(StatusSegment::indicator(&self.look, Icon::Desktop, text))
                    .clickable(true)
                    .state(state),
            ),
        )
    }

    /// The popover of 「이 컴퓨터의 글꼴 n」 above `anchor`: the families drawn in fonts
    /// installed on the machine with their slides, the hint and 「설정에서 끄기」, which opens
    /// 설정 › 글꼴.
    pub(crate) fn installed_popover(&mut self, anchor: &Response) {
        if anchor.clicked() {
            self.hosts.popovers.toggle(StatusPopover::Installed);
        }
        let sections = self.font_report.installed_sections(&self.l10n);
        let link = self.l10n.text(keys::VIEWER_FONTS_INSTALLED_TURN_OFF);
        let look = &self.look;
        let frame = report_frame(colors_of(&anchor.ctx));
        let mut turn_off = false;
        self.hosts
            .popovers
            .show(&StatusPopover::Installed, anchor, frame, |ui| {
                let answer = Report::new(look, &sections).link(link).show(ui);
                turn_off = answer.link.is_some_and(|l| l.clicked());
            });
        if turn_off {
            self.hosts.popovers.close();
            self.open_font_settings();
        }
    }

    /// 「글꼴 대체 n」 while the report has a row, on while its popover is open; its response,
    /// which the popover opens from.
    pub(crate) fn font_indicator(&self, ui: &mut Ui) -> Option<Response> {
        self.shown.as_ref()?;
        let count = self.font_report.count();
        if count == 0 {
            return None;
        }
        let text = self.l10n.text_with(
            keys::VIEWER_STATUS_FONTS_SUBSTITUTED,
            &Args::new().number("count", count as f64),
        );
        let state = match self.hosts.popovers.is_open(&StatusPopover::Fonts) {
            true => StatusState::On,
            false => StatusState::Plain,
        };
        Some(
            ui.add(
                self.indicator(StatusSegment::indicator(&self.look, Icon::TextFont, text))
                    .clickable(true)
                    .state(state),
            ),
        )
    }

    /// The fonts report's popover above `anchor`, 「글꼴 대체 n」: a press on the indicator opens
    /// or closes it through the popover host.
    pub(crate) fn font_popover(&mut self, anchor: &Response) {
        if anchor.clicked() {
            self.hosts.popovers.toggle(StatusPopover::Fonts);
        }
        let sections = self.font_report.sections(&self.l10n);
        let look = &self.look;
        let frame = report_frame(colors_of(&anchor.ctx));
        self.hosts
            .popovers
            .show(&StatusPopover::Fonts, anchor, frame, |ui| {
                ui.add(Report::new(look, &sections));
            });
    }

    /// What the slide area says with nothing open. The desktop shows the start page instead;
    /// the web page, which has none, says where a presentation chosen is read (「뷰어 웹 · 글꼴
    /// 받는 중」).
    pub(crate) fn no_presentation(&self) -> Notice<'_> {
        let texts = self.texts;
        #[cfg(target_arch = "wasm32")]
        if self.fonts_problem().is_some() {
            return Notice::new(self.l10n.text(texts.web_fonts_failed_title))
                .icon(&self.look, Icon::TextFont)
                .hint(self.l10n.text(keys::VIEWER_WEB_FONTS_FAILED_TITLE__HINT));
        }
        #[cfg(target_arch = "wasm32")]
        return Notice::new(self.l10n.text(texts.web_no_document_title))
            .icon(&self.look, Icon::FolderOpen)
            .hint(self.l10n.text(
                // A phone takes no drop from another app (viewer.md 「휴대폰 등급」 시작 쪽).
                match (self.offers_folders(), self.form().phone) {
                    (_, true) => texts.web_phone_hint,
                    (true, false) => texts.web_no_document_title_hint,
                    (false, false) => texts.web_file_only_hint,
                },
            ));
        #[cfg(not(target_arch = "wasm32"))]
        Notice::new(self.l10n.text(texts.no_document_title)).icon(&self.look, Icon::FolderOpen)
    }
}
