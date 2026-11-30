//! The normal view: the toolbar and the status bar (each laid out by the command table), the
//! page list and the page, and the find across the pages.

use crate::App;

use egui::{Response, Ui};
use typecore_l10n::{Args, Message};
use typecore_look::Icon;
use typecore_look::form::Form;
use typecore_look::palette::colors_of;
use typecore_look::tokens::touch;
use typecore_look::widgets::{Notice, Report, StatusSegment, StatusState, report_frame};

use crate::hosts::StatusPopover;
use crate::keys;
use crate::keys::{VIEWER_STATUS_EDITING, VIEWER_STATUS_EDITOR_NAME};
use typecore_session::Holder;

/// Where the page list stands (viewer.md 「너비 등급과 터치 배치」).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListPlace {
    /// Left of the page: landscape and not narrow.
    Side,
    /// A strip under the page: portrait or narrow.
    Strip,
    /// A drawer from the left, opened from the page count: a phone held landscape.
    Drawer,
    /// Folded away while the phone's find bar is open.
    Folded,
}

/// Where the notes pane stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotesPlace {
    /// The pane under the page, as high as its handle leaves it.
    Pane,
    /// Under the strip, the height the page fitted to the width leaves (portrait).
    Rest,
    /// A sheet from the bottom, opened from 「노트」: a phone held landscape.
    Sheet,
    /// Folded away while the phone's find bar is open, the results list in its place.
    Results,
    /// Folded away while the on-screen keyboard leaves the page area too little height.
    Folded,
}

/// The normal view's layout in a form: the list's and the notes' places, whether the status
/// bar stands, and the space 「창에 맞춤」 keeps around the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub list: ListPlace,
    pub notes: NotesPlace,
    pub status: bool,
    pub margin: f32,
}

impl Placement {
    /// The layout of the form `form`, with the phone's find bar open when `finding`: the strip,
    /// the notes and the status bar fold away and the results stand under the page
    /// (viewer.md 「휴대폰 등급」 찾기).
    pub(crate) fn with_find(form: Form, finding: bool, fit_margin: f32) -> Placement {
        let place = Placement::of(form, fit_margin);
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

    pub fn of(form: Form, fit_margin: f32) -> Placement {
        // A pointer window keeps the list at its left and the notes pane under the page.
        if !form.touch() {
            return Placement {
                list: ListPlace::Side,
                notes: NotesPlace::Pane,
                status: true,
                margin: fit_margin,
            };
        }
        let margin = match form.phone {
            true => touch::PHONE_SLIDE_MARGIN,
            false => fit_margin,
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
    /// `fit_margin` is the margin the product keeps around the page fitted to its area.
    pub fn placement(&self, find_bar: bool, fit_margin: f32) -> Placement {
        let mut place = Placement::with_find(self.form(), find_bar, fit_margin);
        // The on-screen keyboard shortens the window below the layout viewport: the notes
        // fold until it goes down (viewer.md 「너비 등급과 터치 배치」).
        if self.keyboard_up() && matches!(place.notes, NotesPlace::Pane | NotesPlace::Rest) {
            place.notes = NotesPlace::Folded;
        }
        place
    }

    /// An indicator as this form shows it: its icon alone in the narrow class, whole elsewhere
    /// (the phone writes its sentence too).
    pub fn indicator<'a>(&self, segment: StatusSegment<'a>) -> StatusSegment<'a> {
        let form = self.form();
        match form.narrow() && !form.phone {
            true => segment.icon_only(),
            false => segment,
        }
    }

    /// 「이 컴퓨터의 글꼴 n」 while a page drawn so far was drawn in a font installed on the
    /// machine, on while its popover is open; its response, which the popover opens from.
    pub fn installed_indicator(&self, ui: &mut Ui) -> Option<Response> {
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
    /// installed on the machine with their pages, the hint and 「설정에서 끄기」, which opens
    /// 설정 › 글꼴.
    pub fn installed_popover(&mut self, anchor: &Response) {
        if anchor.clicked() {
            self.hosts.popovers.toggle(StatusPopover::Installed);
        }
        let sections = self.font_report.installed_sections(&self.l10n, self.texts);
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
    pub fn font_indicator(&self, ui: &mut Ui) -> Option<Response> {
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
    pub fn font_popover(&mut self, anchor: &Response) {
        if anchor.clicked() {
            self.hosts.popovers.toggle(StatusPopover::Fonts);
        }
        let sections = self.font_report.sections(&self.l10n, self.texts);
        let look = &self.look;
        let frame = report_frame(colors_of(&anchor.ctx));
        self.hosts
            .popovers
            .show(&StatusPopover::Fonts, anchor, frame, |ui| {
                ui.add(Report::new(look, &sections));
            });
    }

    /// What the page area says with nothing open. The desktop shows the start page instead;
    /// the web page, which has none, says where a document chosen is read (「뷰어 웹 · 글꼴
    /// 받는 중」).
    pub fn no_document(&self) -> Notice<'_> {
        let texts = self.texts;
        #[cfg(target_arch = "wasm32")]
        if self.fonts_problem().is_some() {
            return Notice::new(self.l10n.text(texts.web_fonts_failed_title))
                .icon(&self.look, Icon::TextFont)
                .hint(self.l10n.text(texts.web_fonts_failed_title_hint));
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

/// What the status bar says of `holder`, the program writing the document: 「편집기에서 고치는
/// 중」 for the product's editor, whose lock files name it `editor_program`, else the program
/// as its lock file names it.
#[must_use]
pub fn writer_message(holder: &Holder, editor_program: &str) -> Message {
    let args = match holder.program == editor_program {
        true => Args::new().message("name", Message::from(VIEWER_STATUS_EDITOR_NAME)),
        false => Args::new().text("name", &holder.program),
    };
    Message::new(VIEWER_STATUS_EDITING, args)
}
