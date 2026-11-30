//! The normal view: the toolbar and the status bar (each laid out by the command table), the
//! slide list and the slide, and the find across the slides.

use crate::show_host::command_of;
use slideglance_panels::keys::VIEWER_SLIDE_POSITION;
use slideglance_panels::show::replayed_deck;
use std::collections::BTreeSet;
use std::sync::Arc;

use egui::{Context, Key, Modifiers, Response, Ui, Vec2, vec2};
use slideglance_canvas::{Canvas, PlayedScene, Playing, SlideDrawer};
use slideglance_panels::tokens::slides::{FIT_MARGIN, SLIDE_SHADOW};
use slideglance_panels::tokens::window::{NOTES_MIN, SLIDE_LIST_WIDTH};
use typecore_canvas::CanvasError;
use typecore_canvas::Mode;
use typecore_canvas::Zoom;
use typecore_l10n::Args;
use typecore_look::Icon;
use typecore_look::form::{Form, WidthClass};
use typecore_look::palette::colors_of;
use typecore_look::tokens::touch;
use typecore_look::wheel::{Pages, Turn};
use typecore_look::widgets::{
    ContextRow, Edge, FindField, FindStep, FindSteps, Label, ListSection, Notice, Report,
    SectionedList, StatusSegment, StatusState, Surface, Tone, Toolbar, ToolbarCommand, ToolbarItem,
    WindowLayout, context_menu, report_frame, status_group,
};
use typecore_render::RenderError;

use crate::frameless::DrawnAt;
use typecore_session::BuildState;

use crate::build_state::writer_message;
use crate::commands::{
    Command, ELEMENT_MENU, Notation, SLIDE_MENU, STATUS_BAR, Slot, TOOLBAR, TOOLBAR_PHONE,
    TOOLBAR_PHONE_WIDE, left_out_of_menus, pinned, shortcut_text,
};
use crate::commands::{ViewerCommand, ViewerCommands};
use crate::components::{
    BuildFailure, ErrorRow, FailedPage, NumberPlace, PendingSlide, Place, SlideScrollBars,
    SlideTile,
};
use crate::hiding::slide_menu_rows;
use crate::hosts::StatusPopover;
#[cfg(not(target_arch = "wasm32"))]
use crate::keys::VIEWER_SLIDES_NO_DECK_TITLE;
use crate::keys::{
    VIEWER_COMMAND_ZOOM_FIT, VIEWER_COMMAND_ZOOM_IN, VIEWER_COMMAND_ZOOM_OUT, VIEWER_FIND_CLOSE,
    VIEWER_FIND_COUNT, VIEWER_FIND_HIT, VIEWER_FIND_NONE, VIEWER_SLIDES_EMPTY_TITLE,
    VIEWER_SLIDES_EMPTY_TITLE__HINT, VIEWER_SLIDES_NOT_BUILT_TITLE,
};
use crate::keys::{
    VIEWER_FONTS_INSTALLED_TURN_OFF, VIEWER_SLIDES_BUILD_FAILED_TITLE,
    VIEWER_SLIDES_BUILD_FAILED_TITLE__HINT, VIEWER_SLIDES_OPEN_IN_EDITOR,
    VIEWER_STATUS_FONTS_INSTALLED, VIEWER_STATUS_FONTS_SUBSTITUTED,
};
#[cfg(target_arch = "wasm32")]
use crate::keys::{
    VIEWER_STATUS_SNAPSHOT, VIEWER_WEB_FILE_ONLY_HINT, VIEWER_WEB_FONTS_FAILED_TITLE,
    VIEWER_WEB_FONTS_FAILED_TITLE__HINT, VIEWER_WEB_NO_DECK_TITLE, VIEWER_WEB_NO_DECK_TITLE__HINT,
    VIEWER_WEB_PHONE_HINT,
};
use crate::reason;
use crate::refusal::ReadingBar;
use crate::{THUMBNAIL_WIDTH, View, Viewer};
use slideglance_panels::SlidesShownOf;
use slideglance_panels::keys::VIEWER_SLIDES_FAILED_TITLE;
use slideglance_panels::{
    LIST_GAP, Panel, SlideListAnswer, SlideListOptions, list_leading, slide_list, status_bar,
};
use typecore_commands::CoreCommand;
use typecore_panels::PanelEnv;
use typecore_panels::shown::Shown;
use typecore_panels::status::{StatusAnswer, StatusCell, ZoomCell, ZoomStep};

/// What a cell the viewer draws on the status bar answers.
enum StatusPress {
    /// A command's button.
    Command(Command),
    /// 「글꼴 대체 n」, which its popover opens from.
    Fonts(Response),
    /// 「이 컴퓨터의 글꼴 n」, which its popover opens from.
    Installed(Response),
    /// 「받지 않은 글꼴 n」, whose press brings the confirmation bar back.
    Missing(Response),
}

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

/// The size of the space `layout` lays out.
fn center_size(layout: &WindowLayout<'_>) -> Vec2 {
    layout.available_size()
}

impl Viewer {
    /// The normal view.
    pub(crate) fn normal(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.follow_theme(ui);
        let mut layout = WindowLayout::new(ui, "normal");
        // On a touch screen the web page with nothing open is the page bar over the notice:
        // no toolbar, list or status bar (mockup 「뷰어 태블릿 · 시작 쪽」).
        #[cfg(target_arch = "wasm32")]
        if self.app.shown.is_none() && self.app.reading.is_none() && self.form().touch() {
            let notice = self.no_presentation();
            layout.body(Surface::Workspace, |ui| ui.add(notice));
            return;
        }
        self.top_bar(&ctx, &mut layout);
        // With nothing open the window body is the start page (「뷰어 · 프레젠테이션 없음」),
        // until a presentation chosen is being read (「여는 중」).
        #[cfg(not(target_arch = "wasm32"))]
        if self.app.shown.is_none() && self.app.reading.is_none() {
            layout.body(Surface::Panel, |ui| self.start_page(ui));
            return;
        }
        let now = ctx.input(|i| i.time);
        self.slides.deck_view.changed.follow(now, &ctx);
        self.follow_flash(now, &ctx);
        if self.app.page.is_none()
            && !self.slides.deck_view.find.query.is_empty()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.close_find();
        }
        let place = self.placement();
        if place.list == ListPlace::Side {
            layout.pane(Edge::Left, SLIDE_LIST_WIDTH, Surface::Panel, |ui| {
                self.slide_list(ui, false)
            });
        }
        self.comments_pane(&mut layout);
        self.animations_pane(&mut layout);
        layout.body(Surface::Workspace, |ui| {
            let mut center = WindowLayout::new(ui, "normal center");
            match place.notes {
                NotesPlace::Pane => self.notes_pane(&mut center, None),
                // Under the strip, the height the slide fitted to the width leaves.
                NotesPlace::Rest => {
                    let rest = self.notes_rest(center_size(&center), place);
                    self.notes_pane(&mut center, Some(rest));
                }
                // Under the slide, the half of the area the keyboard leaves.
                NotesPlace::Results => {
                    let half = center_size(&center).y / 2.0;
                    center.pane(Edge::Bottom, half, Surface::Panel, |ui| {
                        let rect = ui.max_rect();
                        self.find_results_in(ui, Some(rect));
                    });
                }
                NotesPlace::Sheet | NotesPlace::Folded => {}
            }
            // The strip stands while it has previews to show: a file still being read has none.
            if place.list == ListPlace::Strip
                && (self.app.shown.is_some() || self.pending_slides().is_some())
            {
                center.pane(Edge::Bottom, touch::STRIP, Surface::Panel, |ui| {
                    self.slide_list(ui, true)
                });
            }
            // In the narrow layout the bar stands above the slide area, which the slide is
            // fitted to again, instead of over the slide (viewer.md 「너비 등급과 터치 배치」
            // 메시지 막대).
            let narrow = self.form().narrow();
            center.body(Surface::Workspace, |ui| {
                if narrow {
                    self.show_bar_in_flow(ui);
                }
                self.slide_view(ui);
                if place.notes != NotesPlace::Results {
                    self.find_results(ui);
                }
                if !narrow {
                    self.show_bar(ui);
                }
            });
        });
        if place.list == ListPlace::Drawer {
            self.list_drawer(&ctx);
        }
        if place.notes == NotesPlace::Sheet {
            self.notes_sheet(&ctx);
        }
        self.animations_sheet(&ctx);
    }

    /// The normal view's layout in this window's form.
    pub(crate) fn placement(&self) -> Placement {
        let mut place = Placement::with_find(self.form(), self.app.find_bar);
        // The on-screen keyboard shortens the window below the layout viewport: the notes
        // fold until it goes down (viewer.md 「너비 등급과 터치 배치」 발표자 노트 창).
        if self.keyboard_up() && matches!(place.notes, NotesPlace::Pane | NotesPlace::Rest) {
            place.notes = NotesPlace::Folded;
        }
        place
    }

    /// The height left under the slide strip for the notes pane in portrait: the body's height
    /// less the strip and the slide area that fits the slide to the width.
    fn notes_rest(&self, body: Vec2, place: Placement) -> f32 {
        let aspect = self
            .deck()
            .and_then(|d| d.slides.get(self.slides.deck_view.slide).map(|_| d))
            .map(|d| {
                let (w, h) = self
                    .slides
                    .deck_view
                    .canvas
                    .cache()
                    .size_ahead(d, self.slides.deck_view.slide);
                if w > 0.0 { (h / w) as f32 } else { 0.5625 }
            })
            .unwrap_or(0.5625);
        let margin = place.margin;
        let slide = (body.x - 2.0 * margin) * aspect + 2.0 * margin;
        (body.y - touch::STRIP - slide).max(NOTES_MIN)
    }

    /// The title bar (when the viewer draws it), the toolbar and the status bar the normal view
    /// and the sorter share, the bars laid out by the command table; what is pressed on them runs
    /// through [`Viewer::run`] in `ctx`.
    pub(crate) fn top_bar(&mut self, ctx: &Context, layout: &mut WindowLayout<'_>) {
        self.title_bar(ctx, layout);
        self.toolbar(ctx, layout);
        self.variant_bar(ctx, layout);
        // A phone held landscape has no room for the status bar: its position and 「노트」
        // stand in the toolbar (viewer.md 「휴대폰 등급」).
        if !self.placement().status {
            return;
        }
        let env = PanelEnv {
            look: &self.app.look,
            l10n: &self.app.l10n,
            form: self.app.window_form.form(),
            waits: &self.app.font_downloads,
        };
        let answers = status_bar(
            layout,
            self.app.shown.as_ref(),
            &self.slides.deck_view,
            &env,
            self.status_left(),
            self.status_right(),
        );
        if let Some(shown) = &self.app.shown {
            self.slides.deck_view.drew(Panel::StatusBar, shown);
        }
        let mut presses = Vec::new();
        for answer in answers {
            match answer {
                StatusAnswer::App(press) => presses.push(press),
                StatusAnswer::Zoom(step) => presses.push(StatusPress::Command(match step {
                    ZoomStep::Fit => Command::Core(CoreCommand::ZoomFit),
                    ZoomStep::In => Command::Core(CoreCommand::ZoomIn),
                    ZoomStep::Out => Command::Core(CoreCommand::ZoomOut),
                    ZoomStep::Scale(scale) => {
                        self.zoom_to(scale);
                        continue;
                    }
                })),
            }
        }
        for press in presses {
            match press {
                StatusPress::Missing(response) => {
                    if response.clicked() {
                        self.app.font_downloads.later = false;
                    }
                }
                StatusPress::Fonts(anchor) => self.font_popover(&anchor),
                StatusPress::Installed(anchor) => self.installed_popover(&anchor),
                StatusPress::Command(command) => {
                    self.run(ctx, command);
                }
            }
        }
    }

    /// `slots` as the toolbar's items, the find field at its slot.
    fn toolbar_items<'a>(
        &self,
        slots: &[Slot],
        find: FindField<'a>,
    ) -> Vec<ToolbarItem<'a, Pressed>> {
        let l10n = &self.app.l10n;
        let mut find = Some(find);
        slots
            .iter()
            .filter_map(|slot| match *slot {
                Slot::Command(..) | Slot::IconOnly(..) | Slot::FindButton => {
                    let (command, label) = slot.command()?;
                    let spec = command.spec();
                    // A command this build can never run is not shown at all (the web viewer's
                    // 「발표자 보기」), rather than dimmed.
                    if !spec.on_this_platform() {
                        return None;
                    }
                    let icon = command.icon()?;
                    let text = l10n.text(label.unwrap_or(spec.label));
                    let button = ToolbarCommand::new(icon, text, Pressed::Command(command))
                        .on(self.checked(command))
                        .enabled(self.enabled(command));
                    // A touch screen names only the pinned buttons (「열기」); the others show their
                    // names on a long press (viewer.md 「너비 등급과 터치 배치」 도구 막대).
                    let touch_icon = self.form().touch() && !pinned(command);
                    let button = match slot {
                        Slot::IconOnly(..) => button.icon_only(),
                        Slot::FindButton => button.icon_only().at_end(),
                        _ if touch_icon => button.icon_only(),
                        _ => button,
                    };
                    Some(ToolbarItem::Button(match pinned(command) {
                        true => button.pinned(),
                        false => button,
                    }))
                }
                Slot::Menu(command) => {
                    let spec = command.spec();
                    // 「메모」 stands only when the presentation has comments.
                    if !spec.on_this_platform()
                        || (command == Command::Product(ViewerCommand::Comments)
                            && self.slides.deck_view.comments.threads.is_empty())
                        || (command == Command::Product(ViewerCommand::Animations)
                            && !(self.slides.animations.open || self.slide_animated()))
                    {
                        return None;
                    }
                    let icon = command.icon()?;
                    let button =
                        ToolbarCommand::new(icon, l10n.text(spec.label), Pressed::Command(command))
                            .on(self.checked(command))
                            .enabled(self.enabled(command))
                            .in_menu();
                    Some(ToolbarItem::Button(button))
                }
                Slot::Position => {
                    let count = self.slide_count();
                    let number = if count == 0 {
                        0.0
                    } else {
                        self.slides.deck_view.slide as f64 + 1.0
                    };
                    let text = l10n.text_with(
                        VIEWER_SLIDE_POSITION,
                        &Args::new()
                            .number("number", number)
                            .number("count", count as f64),
                    );
                    let button = ToolbarCommand::text(
                        text,
                        Pressed::Command(Command::Product(ViewerCommand::SlideList)),
                    )
                    .on(self.checked(Command::Product(ViewerCommand::SlideList)))
                    .enabled(self.enabled(Command::Product(ViewerCommand::SlideList)))
                    .at_end();
                    Some(ToolbarItem::Button(button))
                }
                Slot::Separator => Some(ToolbarItem::Separator),
                Slot::Find => find.take().map(ToolbarItem::Find),
                Slot::Zoom => None,
            })
            .collect()
    }

    /// The toolbar: the table's slots as the look's toolbar row, which hides names, narrows
    /// the find field and fills 「더 보기」 as the window narrows.
    fn toolbar(&mut self, ctx: &Context, layout: &mut WindowLayout<'_>) {
        let l10n = &self.app.l10n;
        let mut after = Vec::new();
        match (
            self.slides.deck_view.find.hits().len(),
            self.slides.deck_view.find.hit,
        ) {
            (0, _) if self.slides.deck_view.find.found_none => {
                after.push(Label::new(l10n.text(VIEWER_FIND_NONE)).tone(Tone::Error));
            }
            (0, _) => {}
            (n, Some(i)) => {
                let hit = l10n.text_with(
                    VIEWER_FIND_HIT,
                    &Args::new()
                        .number("index", i as f64 + 1.0)
                        .number("count", n as f64),
                );
                after.push(Label::new(hit).tone(Tone::Secondary));
            }
            (n, None) => {
                let found =
                    l10n.text_with(VIEWER_FIND_COUNT, &Args::new().number("count", n as f64));
                after.push(Label::new(found).tone(Tone::Secondary));
            }
        }
        let mut query = self.slides.deck_view.find.query.clone();
        // 「슬라이드에서 찾기」 (Command::Core(CoreCommand::Find)) gives the field the keyboard.
        let focus = std::mem::take(&mut self.app.find_focus);
        // The field is named and hinted as its command, 「슬라이드에서 찾기」, with its key; a
        // touch screen shows no key, and keeps room for the count and the result buttons so
        // opening the find changes no step of the row (viewer.md 「너비 등급과 터치 배치」).
        let form = self.form();
        let mut find = FindField::new(
            &mut query,
            l10n.text(Command::Core(CoreCommand::Find).spec().label),
        )
        .enabled(self.enabled(Command::Core(CoreCommand::Find)))
        .focus(focus);
        if !form.touch()
            && let Some(keys) =
                shortcut_text(l10n, Command::Core(CoreCommand::Find), Notation::of(ctx))
        {
            find = find.shortcut(keys);
        }
        if form.touch() && !(form.phone && self.app.find_bar) {
            let count = l10n.text_with(VIEWER_FIND_COUNT, &Args::new().number("count", 99.0));
            find = find.reserve(Label::new(count).tone(Tone::Secondary));
        }
        for label in after {
            find = find.after(label);
        }
        // The previous and next result buttons stand beside a search's count (viewer.md 「찾기」
        // 결과 있음, 결과 없음).
        if !self.slides.deck_view.find.hits().is_empty() || self.slides.deck_view.find.found_none {
            find = find.steps(FindSteps {
                previous: l10n.text(Command::Core(CoreCommand::PreviousResult).spec().label),
                next: l10n.text(Command::Core(CoreCommand::NextResult).spec().label),
                enabled: self.enabled(Command::Core(CoreCommand::NextResult)),
            });
        }
        // The phone's find bar stands in the toolbar's place: the field across the row and
        // 「닫기」 (viewer.md 「휴대폰 등급」 찾기).
        let items = match form.phone && self.app.find_bar {
            true => vec![
                ToolbarItem::Find(find.stretch()),
                ToolbarItem::Button(
                    ToolbarCommand::text(l10n.text(VIEWER_FIND_CLOSE), Pressed::CloseFind).at_end(),
                ),
            ],
            false => {
                let slots = match (form.phone, form.portrait()) {
                    (true, true) => TOOLBAR_PHONE,
                    (true, false) => TOOLBAR_PHONE_WIDE,
                    (false, _) => TOOLBAR,
                };
                self.toolbar_items(slots, find)
            }
        };
        let mut toolbar = Toolbar::new(&self.app.look, &self.app.l10n, items);
        if form.touch() {
            // Below the wide class a touch screen's find is a button with its popup.
            toolbar = toolbar
                .find_first()
                .find_button(!form.phone && form.width != WidthClass::Wide);
        }
        let answer = layout.toolbar(toolbar);
        match answer.pressed {
            Some(Pressed::Command(command)) => {
                self.run(ctx, command);
            }
            Some(Pressed::CloseFind) => {
                self.app.find_bar = false;
                self.close_find();
            }
            None => {}
        }
        if let Some(popup) = answer.find_popup {
            self.slides.deck_view.find.popup = Some(popup);
        }
        match answer.step {
            Some(FindStep::Previous) => {
                self.run(ctx, Command::Core(CoreCommand::PreviousResult));
            }
            Some(FindStep::Next) => {
                self.run(ctx, Command::Core(CoreCommand::NextResult));
            }
            None => {}
        }
        if let Some(field) = answer.find {
            self.app.text_field = Some(field.rect);
            let entered = field.lost_focus() && field.ctx.input(|i| i.key_pressed(Key::Enter));
            if entered {
                match query == self.slides.deck_view.find.query
                    && !self.slides.deck_view.find.hits().is_empty()
                {
                    true => {
                        let command = match field.ctx.input(|i| i.modifiers.shift) {
                            true => Command::Core(CoreCommand::PreviousResult),
                            false => Command::Core(CoreCommand::NextResult),
                        };
                        self.run(ctx, command);
                    }
                    false => self.search(&query),
                }
                field.request_focus();
            } else if query != self.slides.deck_view.find.query {
                // The hits are the text searched before: a changed text is searched on Return,
                // never stepped through as that text's hits.
                self.slides.deck_view.find.query = query;
                self.slides.deck_view.find.found_none = false;
                self.slides.deck_view.find.forget_hits();
                self.mark_hits();
            }
        }
    }

    /// The status bar's left group (viewer.md 「창 구성」 상태 표시줄): the slide's position, the
    /// UI language, the indicators that hold (the errors of files that do not build, the
    /// program writing the presentation, the fonts, how far a PDF export has come) and what the
    /// status line says. The start page's holds no slide position, and a presentation that did
    /// not build none either; one without slides stands at 「슬라이드 0/0」.
    fn status_left(&self) -> Vec<StatusCell<'_, StatusPress>> {
        let mut cells = vec![StatusCell::Position];
        // The narrow class and the phone leave the language out (viewer.md 「너비 등급과 터치
        // 배치」 상태 표시줄, 「휴대폰 등급」).
        if !self.form().narrow() {
            cells.push(StatusCell::Language);
        }
        cells.push(StatusCell::Errors);
        cells.push(StatusCell::App(Box::new(|ui: &mut Ui| {
            if let Some(writer) = self.app.shown.as_ref().and_then(Shown::writer) {
                let text = self.app.l10n.message(&writer_message(writer));
                ui.add(
                    self.indicator(StatusSegment::indicator(&self.app.look, Icon::Edit, text))
                        .state(StatusState::Accent),
                );
            }
            self.fonts_status(ui).map(StatusPress::Missing)
        })));
        cells.push(StatusCell::App(Box::new(|ui: &mut Ui| {
            self.font_indicator(ui).map(StatusPress::Fonts)
        })));
        cells.push(StatusCell::App(Box::new(|ui: &mut Ui| {
            self.installed_indicator(ui).map(StatusPress::Installed)
        })));
        cells.push(StatusCell::App(Box::new(|ui: &mut Ui| {
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(text) = self.export_progress() {
                ui.add(self.indicator(StatusSegment::indicator(
                    &self.app.look,
                    Icon::ArrowExport,
                    text,
                )));
            }
            // The browser reads a presentation once and watches nothing (viewer.md 「웹」).
            #[cfg(target_arch = "wasm32")]
            if self.app.shown.is_some() {
                let snapshot = self.app.l10n.text(VIEWER_STATUS_SNAPSHOT);
                ui.add(self.indicator(StatusSegment::indicator(
                    &self.app.look,
                    Icon::Info,
                    snapshot,
                )));
            }
            if let Some(text) = self.status() {
                ui.add(StatusSegment::new(&self.app.look, text));
            }
            None
        })));
        cells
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
    fn installed_indicator(&self, ui: &mut Ui) -> Option<Response> {
        self.app.shown.as_ref()?;
        let count = self.app.font_report.installed.len();
        if count == 0 {
            return None;
        }
        let text = self.app.l10n.text_with(
            VIEWER_STATUS_FONTS_INSTALLED,
            &Args::new().number("count", count as f64),
        );
        let state = match self.app.hosts.popovers.is_open(&StatusPopover::Installed) {
            true => StatusState::On,
            false => StatusState::Plain,
        };
        Some(
            ui.add(
                self.indicator(StatusSegment::indicator(
                    &self.app.look,
                    Icon::Desktop,
                    text,
                ))
                .clickable(true)
                .state(state),
            ),
        )
    }

    /// The popover of 「이 컴퓨터의 글꼴 n」 above `anchor`: the families drawn in fonts
    /// installed on the machine with their slides, the hint and 「설정에서 끄기」, which opens
    /// 설정 › 글꼴.
    fn installed_popover(&mut self, anchor: &Response) {
        if anchor.clicked() {
            self.app.hosts.popovers.toggle(StatusPopover::Installed);
        }
        let sections = self.app.font_report.installed_sections(&self.app.l10n);
        let link = self.app.l10n.text(VIEWER_FONTS_INSTALLED_TURN_OFF);
        let look = &self.app.look;
        let frame = report_frame(colors_of(&anchor.ctx));
        let mut turn_off = false;
        self.app
            .hosts
            .popovers
            .show(&StatusPopover::Installed, anchor, frame, |ui| {
                let answer = Report::new(look, &sections).link(link).show(ui);
                turn_off = answer.link.is_some_and(|l| l.clicked());
            });
        if turn_off {
            self.app.hosts.popovers.close();
            self.open_font_settings();
        }
    }

    /// 「글꼴 대체 n」 while the report has a row, on while its popover is open; its response,
    /// which the popover opens from.
    fn font_indicator(&self, ui: &mut Ui) -> Option<Response> {
        self.app.shown.as_ref()?;
        let count = self.app.font_report.count();
        if count == 0 {
            return None;
        }
        let text = self.app.l10n.text_with(
            VIEWER_STATUS_FONTS_SUBSTITUTED,
            &Args::new().number("count", count as f64),
        );
        let state = match self.app.hosts.popovers.is_open(&StatusPopover::Fonts) {
            true => StatusState::On,
            false => StatusState::Plain,
        };
        Some(
            ui.add(
                self.indicator(StatusSegment::indicator(
                    &self.app.look,
                    Icon::TextFont,
                    text,
                ))
                .clickable(true)
                .state(state),
            ),
        )
    }

    /// The fonts report's popover above `anchor`, 「글꼴 대체 n」: a press on the indicator opens
    /// or closes it through the popover host.
    fn font_popover(&mut self, anchor: &Response) {
        if anchor.clicked() {
            self.app.hosts.popovers.toggle(StatusPopover::Fonts);
        }
        let sections = self.app.font_report.sections(&self.app.l10n);
        let look = &self.app.look;
        let frame = report_frame(colors_of(&anchor.ctx));
        self.app
            .hosts
            .popovers
            .show(&StatusPopover::Fonts, anchor, frame, |ui| {
                ui.add(Report::new(look, &sections));
            });
    }

    /// The status bar's right group, the table's status slots: 「노트」 · 「메모」, the view
    /// buttons and, in the normal view, the zoom control; what was pressed.
    fn status_right(&self) -> Vec<StatusCell<'_, StatusPress>> {
        // The start page's status bar holds only the status line; a presentation being opened
        // has the groups, its commands dimmed until its slides are there.
        if self.app.shown.is_none() && self.app.reading.is_none() {
            return Vec::new();
        }
        let mut cells = Vec::new();
        let phone = self.form().phone;
        let mut slots = STATUS_BAR.iter().peekable();
        while let Some(slot) = slots.next() {
            match *slot {
                // 「메모」 stands only when the presentation has comments (viewer.md 「메모 창」);
                // the phone keeps it and the view buttons in 「더 보기」.
                Slot::Command(Command::Product(ViewerCommand::Comments), _)
                    if (self.slides.deck_view.comments.threads.is_empty()
                        && self.app.reading.is_none())
                        || phone => {}
                // 「애니메이션」 stands where the slide shown has animations, or while its
                // display is on, so it can be turned off (viewer.md 「애니메이션 표시」).
                Slot::Command(Command::Product(ViewerCommand::Animations), _)
                    if phone || !(self.slides.animations.open || self.slide_animated()) => {}
                Slot::IconOnly(..) if phone => {}
                Slot::Command(command, label) => {
                    cells.push(StatusCell::App(Box::new(move |ui: &mut Ui| {
                        self.draw_command(ui, Place::Status, command, label, false)
                            .then_some(StatusPress::Command(command))
                    })));
                }
                Slot::IconOnly(command, label) => {
                    // The view buttons stand side by side as one segment (mockup `.status
                    // .seg` holding its `.vb`s): the icons that follow one another share it.
                    let mut group = vec![(command, label)];
                    while let Some(Slot::IconOnly(next, next_label)) = slots.peek().copied() {
                        group.push((*next, *next_label));
                        slots.next();
                    }
                    cells.push(StatusCell::App(Box::new(move |ui: &mut Ui| {
                        status_group(ui, |ui| {
                            let mut pressed = None;
                            for (command, label) in group {
                                if self.draw_command(ui, Place::StatusIcon, command, label, false) {
                                    pressed = Some(StatusPress::Command(command));
                                }
                            }
                            pressed
                        })
                    })));
                }
                // The zoom control stands in the normal view.
                Slot::Zoom if self.slides.view == View::Normal => {
                    cells.push(StatusCell::Zoom(ZoomCell {
                        shown: self.shown_scale(),
                        percent: self.zoom_scale(),
                        zoom_out: self.app.l10n.text(VIEWER_COMMAND_ZOOM_OUT),
                        zoom_in: self.app.l10n.text(VIEWER_COMMAND_ZOOM_IN),
                        fit: self.app.l10n.text(VIEWER_COMMAND_ZOOM_FIT),
                    }));
                }
                Slot::Zoom
                | Slot::Separator
                | Slot::Find
                | Slot::Menu(_)
                | Slot::Position
                | Slot::FindButton => {}
            }
        }
        cells
    }

    /// The slide list ([`slideglance_panels::slide_list`]), or the hatched previews while a
    /// presentation's first build runs; `across`, it is the strip under the slide. A press on a
    /// preview picks it ([`Viewer::pick_slide`]); a row of its menu runs through the command table.
    pub(crate) fn slide_list(&mut self, ui: &mut Ui, across: bool) {
        let Some(shown) = &self.app.shown else {
            self.pending_list(ui, across);
            return;
        };
        let copy = self.enabled(Command::Product(ViewerCommand::CopySlideLocation));
        let notation = Notation::of(ui.ctx());
        let l10n = &self.app.l10n;
        let deck = shown.built().map(|b| Arc::clone(&b.deck));
        let menu = |targets: &BTreeSet<usize>| match &deck {
            Some(deck) => slide_menu_rows(l10n, notation, deck, targets, copy),
            None => Vec::new(),
        };
        let env = PanelEnv {
            look: &self.app.look,
            l10n,
            form: self.app.window_form.form(),
            waits: &self.app.font_downloads,
        };
        let options = SlideListOptions {
            across,
            menu: &menu,
            editing: None,
        };
        let answers = slide_list(ui, shown, &mut self.slides.deck_view, &env, &options);
        let ctx = ui.ctx().clone();
        for answer in answers {
            match answer {
                SlideListAnswer::Pick { slide, modifiers } => self.pick_slide(slide, modifiers),
                SlideListAnswer::Menu { slide, row } => self.tile_menu_pressed(&ctx, slide, row),
                // Editing is off in the viewer: the list answers none of these.
                SlideListAnswer::Reorder { .. }
                | SlideListAnswer::SectionMenu { .. }
                | SlideListAnswer::MoveSection { .. }
                | SlideListAnswer::RenameSection { .. } => {}
            }
        }
    }

    /// The slide list while a presentation's first build runs: once it knows how many slides
    /// it makes, that many hatched previews of a 16:9 slide (viewer.md 「상태와 문구」 빌드하는 중).
    fn pending_list(&mut self, ui: &mut Ui, across: bool) {
        let Some(count) = self.pending_slides() else {
            return;
        };
        let preview = match across {
            true => touch::STRIP_PREVIEW.x,
            false => THUMBNAIL_WIDTH,
        };
        let size = vec2(preview, preview * 9.0 / 16.0);
        let sections = [ListSection::rows(count)];
        let l10n = &self.app.l10n;
        let (extent, place) = match across {
            true => (preview + touch::STRIP_GAP, NumberPlace::BelowCentred),
            false => (size.y + LIST_GAP, NumberPlace::Beside),
        };
        let mut list = SectionedList::new(&self.app.look, "pending list", &sections, extent);
        match across {
            true => list = list.across().inset(touch::STRIP_INSET),
            false => {
                let (top, gap) = list_leading(false);
                list = list.top(top).header_gap(gap);
            }
        }
        list.show(ui, |ui, row| {
            let number = l10n.number(row.index as f64 + 1.0, Some(0));
            ui.add(
                SlideTile::new(None, size, number)
                    .pending(true)
                    .number_place(place),
            );
        });
    }

    /// What the slide area says with nothing open. The desktop shows the start page instead;
    /// the web page, which has none, says where a presentation chosen is read (「뷰어 웹 · 글꼴
    /// 받는 중」).
    fn no_presentation(&self) -> Notice<'_> {
        #[cfg(target_arch = "wasm32")]
        if self.fonts_problem().is_some() {
            return Notice::new(self.app.l10n.text(VIEWER_WEB_FONTS_FAILED_TITLE))
                .icon(&self.app.look, Icon::TextFont)
                .hint(self.app.l10n.text(VIEWER_WEB_FONTS_FAILED_TITLE__HINT));
        }
        #[cfg(target_arch = "wasm32")]
        return Notice::new(self.app.l10n.text(VIEWER_WEB_NO_DECK_TITLE))
            .icon(&self.app.look, Icon::FolderOpen)
            .hint(self.app.l10n.text(
                // A phone takes no drop from another app (viewer.md 「휴대폰 등급」 시작 쪽).
                match (self.offers_folders(), self.form().phone) {
                    (_, true) => VIEWER_WEB_PHONE_HINT,
                    (true, false) => VIEWER_WEB_NO_DECK_TITLE__HINT,
                    (false, false) => VIEWER_WEB_FILE_ONLY_HINT,
                },
            ));
        #[cfg(not(target_arch = "wasm32"))]
        Notice::new(self.app.l10n.text(VIEWER_SLIDES_NO_DECK_TITLE))
            .icon(&self.app.look, Icon::FolderOpen)
    }

    /// The normal view's slide area alone, in a frameless viewer: the slide on the workspace
    /// surface, with no list, notes, bars or results beside it.
    pub(crate) fn frameless_normal(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.follow_theme(ui);
        let now = ctx.input(|i| i.time);
        self.slides.deck_view.changed.follow(now, &ctx);
        self.follow_flash(now, &ctx);
        WindowLayout::new(ui, "normal").body(Surface::Workspace, |ui| self.slide_view(ui));
    }

    fn slide_view(&mut self, ui: &mut Ui) {
        self.preview_follow(ui.ctx());
        let shown_key = self
            .deck()
            .and_then(|d| d.slides.get(self.slides.deck_view.slide))
            .map(|s| s.key.clone());
        if let Some(key) = shown_key {
            self.keep_selection_on(&key);
        }
        let (Some(session), Some(Ok(fonts))) = (
            &self.app.shown,
            self.app.shown.as_ref().and_then(Shown::deck_fonts),
        ) else {
            // The notices and the list of build errors are the frame's: a frameless viewer
            // draws none, and says it in its events and state.
            if self.app.frame.on {
                return;
            }
            // The hand-off to the editor is the desktop's: the web page has no editor to ask.
            #[cfg(not(target_arch = "wasm32"))]
            let editor_offered = self.editor_target().is_some();
            #[cfg(target_arch = "wasm32")]
            let editor_offered = false;
            let mut open_in_editor = false;
            let notice = match (&self.app.shown, self.reading_notice()) {
                (None, Some(reading)) => {
                    let notice = Notice::new(self.app.l10n.message(&reading.title))
                        .icon(&self.app.look, Icon::ArrowSync)
                        .hint(self.app.l10n.message(&reading.hint));
                    Some(match reading.bar {
                        ReadingBar::Done(done) => notice.progress(done),
                        ReadingBar::Busy => notice.busy(),
                    })
                }
                (None, None) => Some(self.no_presentation()),
                (Some(shown), _) if shown.build() == BuildState::Failed => {
                    let rows: Vec<ErrorRow> = shown
                        .errors()
                        .iter()
                        .map(|e| ErrorRow {
                            sentence: self.app.l10n.message(&e.sentence),
                            place: e.place.as_ref().map(|p| self.app.l10n.message(p)),
                        })
                        .collect();
                    let mut failure = BuildFailure::new(
                        &self.app.look,
                        self.app.l10n.text(VIEWER_SLIDES_BUILD_FAILED_TITLE),
                        self.app.l10n.text(VIEWER_SLIDES_BUILD_FAILED_TITLE__HINT),
                        &rows,
                    );
                    if editor_offered {
                        failure = failure.action(self.app.l10n.text(VIEWER_SLIDES_OPEN_IN_EDITOR));
                    }
                    open_in_editor = failure.show(ui).1;
                    None
                }
                (Some(_), _) => Some(Notice::new(
                    self.app.l10n.text(VIEWER_SLIDES_NOT_BUILT_TITLE),
                )),
            };
            match notice {
                Some(notice) => {
                    ui.add(notice);
                }
                None if open_in_editor => {
                    #[cfg(not(target_arch = "wasm32"))]
                    self.open_in_editor();
                }
                None => {}
            }
            return;
        };
        let Some(built) = session.built() else {
            return;
        };
        if built.deck.slides.is_empty() {
            if self.app.frame.on {
                return;
            }
            let empty = Notice::new(self.app.l10n.text(VIEWER_SLIDES_EMPTY_TITLE))
                .icon(&self.app.look, Icon::SlideText)
                .hint(self.app.l10n.text(VIEWER_SLIDES_EMPTY_TITLE__HINT));
            ui.add(empty);
            return;
        }
        self.slides.deck_view.drew(Panel::Canvas, session);
        let options = fonts.options();
        // The zoom keys are the command table's (ZoomIn, ZoomOut, ZoomFit), and so is the
        // slide a swipe moves to (viewer.md 「터치 제스처」). A press selects an element and
        // its words to copy them (viewer.md 「텍스트 선택과 복사」).
        let label = self.page_label();
        // A slide whose ink is replayed is drawn without it.
        let deck_now = replayed_deck(
            self.slides.replay.as_ref(),
            &built.deck,
            self.slides.deck_view.slide,
        );
        let playing = self.preview_drawn();
        let canvas = Canvas::new(
            SlideDrawer::new(&deck_now, &options),
            self.slides.deck_view.slide,
        )
        .mode(Mode::Read)
        .label(label.as_str())
        .reading(self.slides.settings.announce)
        .without_zoom_keys()
        .fit_margin(self.placement().margin)
        .shadow(SLIDE_SHADOW)
        .touch_pan()
        .ahead();
        // 「모두 재생」 draws the slide's animations at their time; its own picture otherwise.
        let (page, played) = self.slides.deck_view.canvas.split();
        let scene = playing
            .as_ref()
            .map(|(timeline, at)| PlayedScene::new(Playing::Step { timeline, at }, played));
        let canvas = match &scene {
            Some(scene) => canvas.scene(scene),
            None => canvas,
        };
        let out = canvas.show(ui, page);
        let skipped = scene.map(|scene| scene.skipped());
        if let Some(skipped) = skipped {
            self.preview_left_out(self.slides.deck_view.slide, &skipped);
        }
        let waiting_fonts = matches!(
            &out.error,
            Some(CanvasError::Render(RenderError::Waiting(_)))
        );
        self.app.frame.note_drawing(
            DrawnAt {
                show: false,
                slide: self.slides.deck_view.slide,
                step: None,
            },
            out.waiting || out.standing || waiting_fonts,
            out.error.is_none(),
            self.asks_for_fonts(out.error.as_ref()),
        );
        if let Some(t) = out.transform {
            self.app.frame.shown_scale = Some(f64::from(t.scale * ui.ctx().pixels_per_point()));
        }
        if out.waiting
            && let Some(t) = out.transform
        {
            let size = self
                .slides
                .deck_view
                .canvas
                .cache()
                .size_ahead(&deck_now, self.slides.deck_view.slide);
            ui.put(t.slide_rect(size.into()), PendingSlide);
        }
        if let (Some(error), Some(t)) = (&out.error, out.transform)
            && !matches!(error, CanvasError::Render(RenderError::Waiting(_)))
        {
            let size = self
                .slides
                .deck_view
                .canvas
                .cache()
                .size_ahead(&deck_now, self.slides.deck_view.slide);
            let title = self.app.l10n.text_with(
                VIEWER_SLIDES_FAILED_TITLE,
                &Args::new().number("number", self.slides.deck_view.slide as f64 + 1.0),
            );
            let reason = self.app.l10n.message(&reason::canvas_error(error));
            ui.add(FailedPage::new(
                &self.app.look,
                title,
                reason,
                t.slide_rect(size.into()),
            ));
        }
        if self.slides.deck_view.canvas.zoom == Zoom::Fit
            && let Some(t) = out.transform
        {
            self.app.fitted = Some(t.scale);
        }
        if !out.fits
            && let Some(t) = out.transform
        {
            let size = self
                .slides
                .deck_view
                .canvas
                .cache()
                .size_ahead(&deck_now, self.slides.deck_view.slide);
            let scrolled =
                SlideScrollBars::new(out.response.rect, t.slide_rect(size.into())).show(ui);
            if scrolled != Vec2::ZERO {
                self.slides.deck_view.canvas.pan += scrolled;
            }
        }
        // A slide waiting for its fonts is not drawn in another face: its card says why, and
        // offers 「받기」 for a group the user has to confirm (viewer.md 「글꼴」).
        if let (Some(CanvasError::Render(RenderError::Waiting(groups))), Some(t)) =
            (&out.error, out.transform)
        {
            let size = self
                .slides
                .deck_view
                .canvas
                .cache()
                .size_ahead(&deck_now, self.slides.deck_view.slide);
            let groups = groups.clone();
            self.waiting_card(
                ui,
                t.slide_rect(size.into()),
                self.slides.deck_view.slide,
                &groups,
                true,
            );
        }
        self.drew(self.slides.deck_view.slide, out.error.as_ref());
        if let Some(t) = out.transform {
            let size = self
                .slides
                .deck_view
                .canvas
                .cache()
                .size_ahead(&deck_now, self.slides.deck_view.slide);
            let slide_rect = t.slide_rect(size.into());
            // A drawing tool on takes the presses over the slide; with none (or the part
            // eraser) a press on a stroke picks it, and the strokes drawn and not yet written
            // stay drawn.
            if self.draws() {
                self.draw_over(ui, out.response.rect, slide_rect);
            } else {
                self.normal_ink(ui, &out.response, t);
                self.draw_pending(ui, out.response.rect, slide_rect);
            }
            let ctx = ui.ctx().clone();
            let shown = self.slides.deck_view.slide;
            self.with_show(Some(&ctx), |cx| {
                cx.draw_replay(ui, shown, slide_rect, out.response.rect);
            });
            self.animation_tags(ui, &t);
            // The ink bar and the view bar are the frame's: a host draws its own from the
            // state and runs the tool commands.
            if !self.app.frame.on {
                let area = out.response.rect;
                let (slot, _) =
                    self.with_show(Some(&ctx), |cx| cx.show_bars(&ctx, area, slide_rect, true));
                if let Some(command) = slot.and_then(command_of) {
                    self.run(&ctx, command);
                }
            }
        }
        if !self.app.frame.on {
            self.slide_menu(ui.ctx(), &out.response);
        }
        // A swipe that starts on the slide turns it, left or up to the next; on a zoomed slide
        // larger than its space the finger scrolls it instead.
        let screen = out.response.rect;
        let swiped = ui.input(|i| self.slides.slide_swipes.read(&i.events, screen));
        // A finger that draws (a drawing tool on, 「터치로 그리기」 on or a pen at work) neither
        // turns the slide nor fits it: its drag is a stroke.
        let by_touch =
            self.draws() && (self.slides.settings.touch_draw || self.drawing_pen_touch());
        if let Some(swipe) = swiped.filter(|_| out.fits && !by_touch) {
            self.swiped(ui.ctx(), swipe);
        }
        self.slide_gestures(ui.ctx(), screen, !by_touch);
        // Scrolling over a slide that fits its space turns it, as PowerPoint's normal view
        // does (viewer.md 「스크롤로 슬라이드 넘기기」); over a zoomed slide larger than its
        // space the canvas scrolls the slide and never turns it.
        let over = out.response.contains_pointer();
        let turns = ui.input(|i| {
            if over && out.fits {
                self.slides
                    .slide_wheel
                    .read(&i.events, i.time, Pages::Normal)
            } else {
                Vec::new()
            }
        });
        // Over the ruler the wheel turns the ruler and no slide.
        let ctx = ui.ctx().clone();
        let turns = match self.with_show(Some(&ctx), |cx| cx.wheel_on_ruler(&ctx)) {
            true => Vec::new(),
            false => turns,
        };
        for turn in turns {
            let command = match turn {
                Turn::Next => Command::Product(ViewerCommand::NextSlide),
                Turn::Previous => Command::Product(ViewerCommand::PreviousSlide),
            };
            self.run(ui.ctx(), command);
        }
    }

    /// The menu a secondary click on the slide opens, its rows run through the table:
    /// [`ELEMENT_MENU`]'s commands on an element, which the press selected, and
    /// [`SLIDE_MENU`]'s where no element is.
    fn slide_menu(&mut self, ctx: &Context, response: &Response) {
        let menu = match self.has_selection() {
            true => ELEMENT_MENU,
            false => SLIDE_MENU,
        };
        let notation = Notation::of(ctx);
        let commands: Vec<Command> = menu
            .iter()
            .copied()
            .filter(|c| !left_out_of_menus(*c, self.enabled(*c)))
            .collect();
        let rows: Vec<ContextRow> = commands
            .iter()
            .map(|c| ContextRow {
                text: self.app.l10n.text(c.spec().label),
                shortcut: shortcut_text(&self.app.l10n, *c, notation),
                enabled: self.enabled(*c),
                reason: None,
            })
            .collect();
        if let Some(i) = context_menu(&self.app.look, response, &rows) {
            self.run(ctx, commands[i]);
        }
    }
}
