//! The normal view: the toolbar and the status bar (each laid out by the command table), the
//! slide list and the slide, and the find across the slides.

use std::mem;
use std::ops::Range;

use egui::{Context, Key, Modifiers, Response, TextureId, Ui, Vec2, vec2};
use slideglance_canvas::{Ahead, Canvas, CanvasError, Mode, Need, Playing, ZOOM_STEPS, Zoom};
use slideglance_l10n::Args;
use slideglance_look::Icon;
use slideglance_look::form::{Form, WidthClass};
use slideglance_look::palette::colors_of;
use slideglance_look::tokens::slides::{FIT_MARGIN, LIST_HEADER_GAP, SECTION_INSET, SLIDE_SHADOW};
use slideglance_look::tokens::touch;
use slideglance_look::tokens::window::{NOTES_MIN, SLIDE_LIST_WIDTH};
use slideglance_look::wheel::{Pages, Turn};
use slideglance_look::widgets::{
    ContextRow, Edge, FindField, FindStep, FindSteps, Label, ListSection, Notice, Report,
    SectionedList, StatusSegment, StatusState, Surface, Tone, Toolbar, ToolbarCommand, ToolbarItem,
    WindowLayout, ZoomAnswer, ZoomNames, ZoomSlider, context_menu, report_frame, status_group,
};
use slideglance_render::RenderError;

use crate::frameless::DrawnAt;
use slideglance_session::BuildState;

use crate::build_state::writer_message;
use crate::commands::{
    Command, ELEMENT_MENU, Notation, SLIDE_MENU, STATUS_BAR, Slot, TOOLBAR, TOOLBAR_PHONE,
    TOOLBAR_PHONE_WIDE, left_out_of_menus, pinned, shortcut_text,
};
use crate::components::{
    BuildFailure, ErrorRow, FailedSlide, NumberPlace, PendingSlide, Place, SlideScrollBars,
    SlideTile, thumbnail_height,
};
use crate::hiding::tile_menu;
use crate::hosts::StatusPopover;
#[cfg(not(target_arch = "wasm32"))]
use crate::keys::VIEWER_SLIDES_NO_DECK_TITLE;
use crate::keys::{
    VIEWER_COMMAND_ZOOM_FIT, VIEWER_COMMAND_ZOOM_IN, VIEWER_COMMAND_ZOOM_OUT, VIEWER_FIND_CLOSE,
    VIEWER_FIND_COUNT, VIEWER_FIND_HIT, VIEWER_FIND_NONE, VIEWER_SLIDE_POSITION,
    VIEWER_SLIDES_EMPTY_TITLE, VIEWER_SLIDES_EMPTY_TITLE__HINT, VIEWER_SLIDES_NOT_BUILT_TITLE,
    VIEWER_SLIDES_STATE_CHANGED, VIEWER_SLIDES_STATE_FAILED, VIEWER_SLIDES_STATE_HIDDEN,
    VIEWER_SLIDES_STATE_HITS, VIEWER_ZOOM_SLIDER,
};
use crate::keys::{
    VIEWER_FONTS_INSTALLED_TURN_OFF, VIEWER_SLIDES_BUILD_FAILED_TITLE,
    VIEWER_SLIDES_BUILD_FAILED_TITLE__HINT, VIEWER_SLIDES_FAILED_TITLE,
    VIEWER_SLIDES_OPEN_IN_EDITOR, VIEWER_STATUS_ERRORS, VIEWER_STATUS_FONTS_INSTALLED,
    VIEWER_STATUS_FONTS_SUBSTITUTED,
};
#[cfg(target_arch = "wasm32")]
use crate::keys::{
    VIEWER_STATUS_SNAPSHOT, VIEWER_WEB_FILE_ONLY_HINT, VIEWER_WEB_FONTS_FAILED_TITLE,
    VIEWER_WEB_FONTS_FAILED_TITLE__HINT, VIEWER_WEB_NO_DECK_TITLE, VIEWER_WEB_NO_DECK_TITLE__HINT,
    VIEWER_WEB_PHONE_HINT,
};
use crate::reason;
use crate::refusal::ReadingBar;
use crate::{THUMBNAIL_WIDTH, View, Viewer, shown_in_show};
use slideglance_panels::Shown;
use slideglance_panels::slide_runs;

/// What was pressed on the status bar's right group.
#[derive(Clone, Copy, Debug, PartialEq)]
enum StatusPress {
    /// A command's button, or the zoom control's 「−」, 「+」 or fit button.
    Command(Command),
    /// The zoom slider, at this step.
    Zoom(f32),
}

/// The status bar's indicators that open a popover, each the response it opens from.
pub(crate) struct StatusAnchors {
    fonts: Option<Response>,
    installed: Option<Response>,
    /// 「받지 않은 글꼴 n」, whose press brings the confirmation bar back.
    missing: Option<Response>,
}

/// What a slide's preview shows for what the canvas answered of it.
pub(crate) struct TileParts {
    pub picture: Option<TextureId>,
    /// Still being drawn, or waiting for faces on their way: hatched.
    pub pending: bool,
    /// Could not be drawn: `image_off`.
    pub failed: bool,
    /// Waits for a font group the user has to confirm: `text_font`.
    pub no_font: bool,
}

/// The parts of a preview for `ahead`; `waits` tells whether a slide waiting for groups waits
/// for one the user has to confirm, so its preview is marked with the fonts icon, while one
/// whose faces are on their way stays hatched (viewer.md 「글꼴」).
pub(crate) fn tile_parts(ahead: Ahead, waits: impl Fn(&[String]) -> bool) -> TileParts {
    let (picture, pending, failed, no_font) = match ahead {
        Ahead::Drawn(t) | Ahead::Standing(t) => (Some(t), false, false, false),
        Ahead::Waiting => (None, true, false, false),
        Ahead::Failed(CanvasError::Render(RenderError::Waiting(groups))) => match waits(&groups) {
            true => (None, false, false, true),
            false => (None, true, false, false),
        },
        Ahead::Failed(_) => (None, false, true, false),
    };
    TileParts {
        picture,
        pending,
        failed,
        no_font,
    }
}

/// The space between two previews of the slide list.
const LIST_GAP: f32 = 18.0;

/// The space the slide list leaves above its first section or preview, and under each section
/// header (viewer.md 「치수」 슬라이드 목록 · 첫 미리 보기). A first section's header stands
/// [`SECTION_INSET`] below the list's top; a list with no header above its first preview leaves
/// the same two spaces, so the preview stands where it does under a header less the header's own
/// height.
fn list_leading(first_is_named: bool) -> (f32, f32) {
    match first_is_named {
        true => (SECTION_INSET, LIST_HEADER_GAP),
        false => (SECTION_INSET + LIST_HEADER_GAP, LIST_HEADER_GAP),
    }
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

/// How a list of previews moved from one frame to the next: the rows it showed last, which
/// way it last scrolled, and whether the last frame showed other rows than the one before.
#[derive(Clone, Debug, Default)]
pub(crate) struct ListMotion {
    last: Range<usize>,
    down: bool,
    pub(crate) moved: bool,
    /// Whether the list's next frame scrolls it back to its start.
    from_top: bool,
}

impl ListMotion {
    /// Makes the list's next frame start from its top: another presentation opened over it.
    pub(crate) fn start_from_top(&mut self) {
        self.from_top = true;
    }

    /// Whether the list's frame now drawn starts from its top; asked once for each opening.
    pub(crate) fn take_top(&mut self) -> bool {
        mem::take(&mut self.from_top)
    }

    /// After a frame that showed the rows `shown` of `count`, `screenful` rows being one screen:
    /// the rows to draw next, a screenful past the end the list last scrolled toward, nearest
    /// first, then a screenful past the other end.
    pub(crate) fn ahead(
        &mut self,
        shown: &Range<usize>,
        screenful: usize,
        count: usize,
    ) -> Vec<usize> {
        self.moved = *shown != self.last;
        if shown.start != self.last.start {
            self.down = shown.start > self.last.start;
        }
        self.last = shown.clone();
        if shown.is_empty() {
            return Vec::new();
        }
        let after = shown.end..(shown.end + screenful).min(count);
        let before = shown.start.saturating_sub(screenful)..shown.start;
        match self.down {
            true => after.chain(before.rev()).collect(),
            false => before.rev().chain(after).collect(),
        }
    }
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
        if self.shown.is_none() && self.reading.is_none() && self.form().touch() {
            let notice = self.no_presentation();
            layout.body(Surface::Workspace, |ui| ui.add(notice));
            return;
        }
        self.top_bar(&ctx, &mut layout);
        // With nothing open the window body is the start page (「뷰어 · 프레젠테이션 없음」),
        // until a presentation chosen is being read (「여는 중」).
        #[cfg(not(target_arch = "wasm32"))]
        if self.shown.is_none() && self.reading.is_none() {
            layout.body(Surface::Panel, |ui| self.start_page(ui));
            return;
        }
        let now = ctx.input(|i| i.time);
        self.changed.follow(now, &ctx);
        self.follow_flash(now, &ctx);
        if self.page.is_none()
            && !self.query.is_empty()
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
                && (self.shown.is_some() || self.pending_slides().is_some())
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
        let mut place = Placement::with_find(self.form(), self.find_bar);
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
            .and_then(|d| d.slides.get(self.deck_view.slide).map(|_| d))
            .map(|d| {
                let (w, h) = self
                    .deck_view
                    .canvas
                    .cache()
                    .size_ahead(d, self.deck_view.slide);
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
        let (anchors, pressed) =
            layout.status_bar(|ui| self.status_left(ui), |ui| self.status_right(ui));
        if anchors.missing.is_some_and(|r| r.clicked()) {
            self.font_downloads.later = false;
        }
        if let Some(anchor) = anchors.fonts {
            self.font_popover(&anchor);
        }
        if let Some(anchor) = anchors.installed {
            self.installed_popover(&anchor);
        }
        match pressed {
            Some(StatusPress::Command(command)) => {
                self.run(ctx, command);
            }
            Some(StatusPress::Zoom(scale)) => {
                self.zoom_to(scale);
            }
            None => {}
        }
    }

    /// `slots` as the toolbar's items, the find field at its slot.
    fn toolbar_items<'a>(
        &self,
        slots: &[Slot],
        find: FindField<'a>,
    ) -> Vec<ToolbarItem<'a, Pressed>> {
        let l10n = &self.l10n;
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
                    let icon = spec.icon?;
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
                        || (command == Command::Comments && self.comments.threads.is_empty())
                        || (command == Command::Animations
                            && !(self.animations.open || self.slide_animated()))
                    {
                        return None;
                    }
                    let icon = spec.icon?;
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
                        self.deck_view.slide as f64 + 1.0
                    };
                    let text = l10n.text_with(
                        VIEWER_SLIDE_POSITION,
                        &Args::new()
                            .number("number", number)
                            .number("count", count as f64),
                    );
                    let button = ToolbarCommand::text(text, Pressed::Command(Command::SlideList))
                        .on(self.checked(Command::SlideList))
                        .enabled(self.enabled(Command::SlideList))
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
        let l10n = &self.l10n;
        let mut after = Vec::new();
        match (self.hits.len(), self.hit) {
            (0, _) if self.found_none => {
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
        let mut query = self.query.clone();
        // 「슬라이드에서 찾기」 (Command::Find) gives the field the keyboard.
        let focus = std::mem::take(&mut self.find_focus);
        // The field is named and hinted as its command, 「슬라이드에서 찾기」, with its key; a
        // touch screen shows no key, and keeps room for the count and the result buttons so
        // opening the find changes no step of the row (viewer.md 「너비 등급과 터치 배치」).
        let form = self.form();
        let mut find = FindField::new(&mut query, l10n.text(Command::Find.spec().label))
            .enabled(self.enabled(Command::Find))
            .focus(focus);
        if !form.touch()
            && let Some(keys) = shortcut_text(l10n, Command::Find, Notation::of(ctx))
        {
            find = find.shortcut(keys);
        }
        if form.touch() && !(form.phone && self.find_bar) {
            let count = l10n.text_with(VIEWER_FIND_COUNT, &Args::new().number("count", 99.0));
            find = find.reserve(Label::new(count).tone(Tone::Secondary));
        }
        for label in after {
            find = find.after(label);
        }
        // The previous and next result buttons stand beside a search's count (viewer.md 「찾기」
        // 결과 있음, 결과 없음).
        if !self.hits.is_empty() || self.found_none {
            find = find.steps(FindSteps {
                previous: l10n.text(Command::PreviousResult.spec().label),
                next: l10n.text(Command::NextResult.spec().label),
                enabled: self.enabled(Command::NextResult),
            });
        }
        // The phone's find bar stands in the toolbar's place: the field across the row and
        // 「닫기」 (viewer.md 「휴대폰 등급」 찾기).
        let items = match form.phone && self.find_bar {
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
        let mut toolbar = Toolbar::new(&self.look, &self.l10n, items);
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
                self.find_bar = false;
                self.close_find();
            }
            None => {}
        }
        if let Some(popup) = answer.find_popup {
            self.find_popup = Some(popup);
        }
        match answer.step {
            Some(FindStep::Previous) => {
                self.run(ctx, Command::PreviousResult);
            }
            Some(FindStep::Next) => {
                self.run(ctx, Command::NextResult);
            }
            None => {}
        }
        if let Some(field) = answer.find {
            self.text_field = Some(field.rect);
            let entered = field.lost_focus() && field.ctx.input(|i| i.key_pressed(Key::Enter));
            if entered {
                match query == self.query && !self.hits.is_empty() {
                    true => {
                        let command = match field.ctx.input(|i| i.modifiers.shift) {
                            true => Command::PreviousResult,
                            false => Command::NextResult,
                        };
                        self.run(ctx, command);
                    }
                    false => self.search(&query),
                }
                field.request_focus();
            } else if query != self.query {
                // The hits are the text searched before: a changed text is searched on Return,
                // never stepped through as that text's hits.
                self.query = query;
                self.found_none = false;
                self.hits.clear();
                self.hit = None;
                self.mark_hits();
            }
        }
    }

    /// The status bar's left group (viewer.md 「창 구성」 상태 표시줄): the slide's position, the
    /// UI language, the indicators that hold (the errors of files that do not build, the
    /// program writing the presentation, the fonts, how far a PDF export has come) and what the
    /// status line says. The start page's holds no slide position, and a presentation that did
    /// not build none either; one without slides stands at 「슬라이드 0/0」.
    fn status_left(&self, ui: &mut Ui) -> StatusAnchors {
        let count = self.slide_count();
        if self.deck().is_some() {
            let number = match count {
                0 => 0.0,
                _ => self.deck_view.slide as f64 + 1.0,
            };
            let position = self.l10n.text_with(
                VIEWER_SLIDE_POSITION,
                &Args::new()
                    .number("number", number)
                    .number("count", count as f64),
            );
            ui.add(StatusSegment::new(&self.look, position));
        }
        let form = self.form();
        // The narrow class and the phone leave the language out (viewer.md 「너비 등급과 터치
        // 배치」 상태 표시줄, 「휴대폰 등급」).
        if !form.narrow() {
            ui.add(StatusSegment::new(&self.look, self.language_name()));
        }
        if let Some(count) = self.error_count() {
            let errors = self.l10n.text_with(
                VIEWER_STATUS_ERRORS,
                &Args::new().number("count", count as f64),
            );
            ui.add(StatusSegment::new(&self.look, errors));
        }
        if let Some(writer) = self.shown.as_ref().and_then(Shown::writer) {
            let text = self.l10n.message(&writer_message(writer));
            ui.add(
                self.indicator(StatusSegment::indicator(&self.look, Icon::Edit, text))
                    .state(StatusState::Accent),
            );
        }
        let missing = self.fonts_status(ui);
        let fonts = self.font_indicator(ui);
        let installed = self.installed_indicator(ui);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(text) = self.export_progress() {
            ui.add(self.indicator(StatusSegment::indicator(
                &self.look,
                Icon::ArrowExport,
                text,
            )));
        }
        // The browser reads a presentation once and watches nothing (viewer.md 「웹」).
        #[cfg(target_arch = "wasm32")]
        if self.shown.is_some() {
            let snapshot = self.l10n.text(VIEWER_STATUS_SNAPSHOT);
            ui.add(self.indicator(StatusSegment::indicator(&self.look, Icon::Info, snapshot)));
        }
        if let Some(text) = self.status() {
            ui.add(StatusSegment::new(&self.look, text));
        }
        StatusAnchors {
            fonts,
            installed,
            missing,
        }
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

    /// How many errors the slide area lists while the files have never built; `None` once
    /// they have, or while nothing is shown.
    fn error_count(&self) -> Option<usize> {
        let shown = self.shown.as_ref()?;
        (shown.build() == BuildState::Failed && shown.built().is_none())
            .then(|| shown.errors().len())
    }

    /// 「이 컴퓨터의 글꼴 n」 while a slide drawn so far was drawn in a font installed on the
    /// machine, on while its popover is open; its response, which the popover opens from.
    fn installed_indicator(&self, ui: &mut Ui) -> Option<Response> {
        self.shown.as_ref()?;
        let count = self.font_report.installed.len();
        if count == 0 {
            return None;
        }
        let text = self.l10n.text_with(
            VIEWER_STATUS_FONTS_INSTALLED,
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
    fn installed_popover(&mut self, anchor: &Response) {
        if anchor.clicked() {
            self.hosts.popovers.toggle(StatusPopover::Installed);
        }
        let sections = self.font_report.installed_sections(&self.l10n);
        let link = self.l10n.text(VIEWER_FONTS_INSTALLED_TURN_OFF);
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
    fn font_indicator(&self, ui: &mut Ui) -> Option<Response> {
        self.shown.as_ref()?;
        let count = self.font_report.count();
        if count == 0 {
            return None;
        }
        let text = self.l10n.text_with(
            VIEWER_STATUS_FONTS_SUBSTITUTED,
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
    fn font_popover(&mut self, anchor: &Response) {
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

    /// The status bar's right group, the table's status slots: 「노트」 · 「메모」, the view
    /// buttons and, in the normal view, the zoom control; what was pressed.
    fn status_right(&self, ui: &mut Ui) -> Option<StatusPress> {
        // The start page's status bar holds only the status line; a presentation being opened
        // has the groups, its commands dimmed until its slides are there.
        if self.shown.is_none() && self.reading.is_none() {
            return None;
        }
        let mut pressed = None;
        let phone = self.form().phone;
        let mut slots = STATUS_BAR.iter().peekable();
        while let Some(slot) = slots.next() {
            match *slot {
                // 「메모」 stands only when the presentation has comments (viewer.md 「메모 창」);
                // the phone keeps it and the view buttons in 「더 보기」.
                Slot::Command(Command::Comments, _)
                    if (self.comments.threads.is_empty() && self.reading.is_none()) || phone => {}
                // 「애니메이션」 stands where the slide shown has animations, or while its
                // display is on, so it can be turned off (viewer.md 「애니메이션 표시」).
                Slot::Command(Command::Animations, _)
                    if phone || !(self.animations.open || self.slide_animated()) => {}
                Slot::IconOnly(..) if phone => {}
                Slot::Command(command, label) => {
                    if self.draw_command(ui, Place::Status, command, label, false) {
                        pressed = Some(StatusPress::Command(command));
                    }
                }
                Slot::IconOnly(command, label) => {
                    // The view buttons stand side by side as one segment (mockup `.status
                    // .seg` holding its `.vb`s): the icons that follow one another share it.
                    let mut group = vec![(command, label)];
                    while let Some(Slot::IconOnly(next, next_label)) = slots.peek().copied() {
                        group.push((*next, *next_label));
                        slots.next();
                    }
                    status_group(ui, |ui| {
                        for (command, label) in group {
                            if self.draw_command(ui, Place::StatusIcon, command, label, false) {
                                pressed = Some(StatusPress::Command(command));
                            }
                        }
                    });
                }
                Slot::Zoom => {
                    if let Some(press) = self.zoom_control(ui) {
                        pressed = Some(press);
                    }
                }
                Slot::Separator
                | Slot::Find
                | Slot::Menu(_)
                | Slot::Position
                | Slot::FindButton => {}
            }
        }
        pressed
    }

    /// The zoom control of the normal view: its 「−」 and 「+」 are 「축소」 and 「확대」, its
    /// fit button 「창에 맞춤」, its slider a step of the zoom.
    fn zoom_control(&self, ui: &mut Ui) -> Option<StatusPress> {
        if self.view != View::Normal {
            return None;
        }
        let shown = self.shown_scale();
        // Before a slide is drawn (none built, none in the presentation) no scale is known.
        let percent = self.zoom_label();
        let l10n = &self.l10n;
        let names = ZoomNames {
            zoom_out: l10n.text(VIEWER_COMMAND_ZOOM_OUT),
            zoom_in: l10n.text(VIEWER_COMMAND_ZOOM_IN),
            slider: l10n.text(VIEWER_ZOOM_SLIDER),
            fit: l10n.text(VIEWER_COMMAND_ZOOM_FIT),
        };
        let form = self.form();
        let mut slider = ZoomSlider::new(&self.look, &ZOOM_STEPS, shown, percent, names)
            .fitted(self.deck_view.canvas.zoom == Zoom::Fit);
        // A touch screen narrower than the wide class changes the scale with two fingers.
        if form.touch() && form.width != WidthClass::Wide {
            slider = slider.compact();
        }
        let answer = slider.show(ui)?;
        // 「−」 and 「+」 answer the step next to the scale shown, which is what 「축소」 and
        // 「확대」 show; any other step is the slider's.
        let step = |larger| match Zoom::step(shown, larger) {
            Zoom::Scale(scale) => Some(scale),
            Zoom::Fit => None,
        };
        Some(match answer {
            ZoomAnswer::Fit => StatusPress::Command(Command::ZoomFit),
            ZoomAnswer::Scale(scale) if Some(scale) == step(true) => {
                StatusPress::Command(Command::ZoomIn)
            }
            ZoomAnswer::Scale(scale) if Some(scale) == step(false) => {
                StatusPress::Command(Command::ZoomOut)
            }
            ZoomAnswer::Scale(scale) => StatusPress::Zoom(scale),
        })
    }

    /// The slide list: the previews on the screen drawn ahead ([`Need::Shown`]), hatched
    /// until they land, and a screenful past each end of them asked for next
    /// ([`Need::Ahead`]), the way it last scrolled first. `across`, it is the strip under the
    /// slide: the same previews side by side, 160 wide with their numbers under them
    /// (viewer.md 「터치 치수」 슬라이드 띠).
    pub(crate) fn slide_list(&mut self, ui: &mut Ui, across: bool) {
        if self.shown.is_none() {
            self.pending_list(ui, across);
            return;
        }
        let (Some(session), Some(Ok(_))) =
            (&self.shown, self.shown.as_ref().and_then(Shown::deck_fonts))
        else {
            return;
        };
        let Some(built) = session.built() else {
            return;
        };
        let deck = &built.deck;
        if deck.slides.is_empty() {
            return;
        }
        let (width, slide_height) = self.deck_view.canvas.cache().size_ahead(deck, 0);
        let preview = match across {
            true => touch::STRIP_PREVIEW.x,
            false => THUMBNAIL_WIDTH,
        };
        let height = thumbnail_height(preview, width, slide_height);
        let size = vec2(preview, height);
        let runs = slide_runs(deck);
        let sections = self.list_sections(&runs, |run| run.len);
        let scale = f64::from(preview * ui.ctx().pixels_per_point()) / width.max(1.0);
        let extent = match across {
            true => preview + touch::STRIP_GAP,
            false => height + LIST_GAP,
        };
        let place = match across {
            true => NumberPlace::BelowCentred,
            false => NumberPlace::Beside,
        };
        let copy = self.enabled(Command::CopySlideLocation);
        let counts: Vec<usize> = (0..deck.slides.len()).map(|i| self.hits_on(i)).collect();
        let hits_on = |i: usize| counts.get(i).copied().unwrap_or(0);
        let downloads = &self.font_downloads;
        let waits = |groups: &[String]| groups.iter().any(|g| downloads.missing(g));
        let (canvas, l10n, chosen) = (&mut self.deck_view.canvas, &self.l10n, self.deck_view.slide);
        let (look, chosen_set, changed) = (&self.look, &self.picked, &self.changed);
        let notation = Notation::of(ui.ctx());
        let mut picked = None;
        let mut menu = None;
        let mut list = SectionedList::new(look, "slide list", &sections, extent);
        // The list follows the slide shown: when it is another slide than the one the list was
        // last scrolled to, the list scrolls to it (a slide already in view moves nothing).
        let follow = (self.list_followed != Some(chosen)).then_some(chosen);
        self.list_followed = Some(chosen);
        list = list.scroll_to(follow).from_top(self.list_motion.take_top());
        match across {
            true => list = list.across().inset(touch::STRIP_INSET),
            false => {
                let (top, gap) = list_leading(runs.first().is_some_and(|run| run.name.is_some()));
                list = list.top(top).header_gap(gap);
            }
        }
        let list = list.show(ui, |ui, row| {
            let index = row.index;
            let shown =
                canvas
                    .cache_mut()
                    .picture_ahead(ui.ctx(), deck, index, scale, Need::Shown, false);
            let TileParts {
                picture,
                pending,
                failed,
                no_font,
            } = tile_parts(shown, waits);
            let hidden = !shown_in_show(deck, index);
            let hits = hits_on(index);
            let just_changed = changed.holds(&deck.slides[index].key);
            let mut states = Vec::new();
            if hidden {
                states.push(l10n.text(VIEWER_SLIDES_STATE_HIDDEN));
            }
            if failed {
                states.push(l10n.text(VIEWER_SLIDES_STATE_FAILED));
            }
            if hits > 0 {
                states.push(l10n.text_with(
                    VIEWER_SLIDES_STATE_HITS,
                    &Args::new().number("count", hits as f64),
                ));
            }
            if just_changed {
                states.push(l10n.text(VIEWER_SLIDES_STATE_CHANGED));
            }
            let tile = SlideTile::new(picture, size, l10n.number(index as f64 + 1.0, Some(0)))
                .look(look)
                .number_place(place)
                .pending(pending)
                .failed(failed.then_some(look))
                .no_font(no_font.then_some(look))
                .chosen(index == chosen || chosen_set.contains(&index))
                .hidden(hidden)
                .hits((hits > 0).then(|| l10n.number(hits as f64, Some(0))))
                .changed(just_changed.then(|| l10n.text(VIEWER_SLIDES_STATE_CHANGED)))
                .states(states);
            let response = ui.add(tile);
            if response.clicked() {
                picked = Some((index, ui.input(|i| i.modifiers)));
            }
            if let Some(asked) = tile_menu(
                look, l10n, notation, &response, deck, chosen_set, chosen, index, copy,
            ) {
                menu = Some(asked);
            }
        });
        let ctx = ui.ctx().clone();
        for index in self
            .list_motion
            .ahead(&list.shown, list.screenful, deck.slides.len())
        {
            let _ = self.deck_view.canvas.cache_mut().picture_ahead(
                &ctx,
                deck,
                index,
                scale,
                Need::Ahead,
                false,
            );
        }
        self.fold_pressed(&runs, list);
        if let Some((index, modifiers)) = picked {
            self.pick_slide(index, modifiers);
        }
        if let Some(menu) = menu {
            self.tile_menu_pressed(&ctx, menu);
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
        let l10n = &self.l10n;
        let (extent, place) = match across {
            true => (preview + touch::STRIP_GAP, NumberPlace::BelowCentred),
            false => (size.y + LIST_GAP, NumberPlace::Beside),
        };
        let mut list = SectionedList::new(&self.look, "pending list", &sections, extent);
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
            return Notice::new(self.l10n.text(VIEWER_WEB_FONTS_FAILED_TITLE))
                .icon(&self.look, Icon::TextFont)
                .hint(self.l10n.text(VIEWER_WEB_FONTS_FAILED_TITLE__HINT));
        }
        #[cfg(target_arch = "wasm32")]
        return Notice::new(self.l10n.text(VIEWER_WEB_NO_DECK_TITLE))
            .icon(&self.look, Icon::FolderOpen)
            .hint(self.l10n.text(
                // A phone takes no drop from another app (viewer.md 「휴대폰 등급」 시작 쪽).
                match (self.offers_folders(), self.form().phone) {
                    (_, true) => VIEWER_WEB_PHONE_HINT,
                    (true, false) => VIEWER_WEB_NO_DECK_TITLE__HINT,
                    (false, false) => VIEWER_WEB_FILE_ONLY_HINT,
                },
            ));
        #[cfg(not(target_arch = "wasm32"))]
        Notice::new(self.l10n.text(VIEWER_SLIDES_NO_DECK_TITLE)).icon(&self.look, Icon::FolderOpen)
    }

    /// The normal view's slide area alone, in a frameless viewer: the slide on the workspace
    /// surface, with no list, notes, bars or results beside it.
    pub(crate) fn frameless_normal(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.follow_theme(ui);
        let now = ctx.input(|i| i.time);
        self.changed.follow(now, &ctx);
        self.follow_flash(now, &ctx);
        WindowLayout::new(ui, "normal").body(Surface::Workspace, |ui| self.slide_view(ui));
    }

    fn slide_view(&mut self, ui: &mut Ui) {
        self.preview_follow(ui.ctx());
        let shown_key = self
            .deck()
            .and_then(|d| d.slides.get(self.deck_view.slide))
            .map(|s| s.key.clone());
        if let Some(key) = shown_key {
            self.keep_selection_on(&key);
        }
        let (Some(session), Some(Ok(fonts))) =
            (&self.shown, self.shown.as_ref().and_then(Shown::deck_fonts))
        else {
            // The notices and the list of build errors are the frame's: a frameless viewer
            // draws none, and says it in its events and state.
            if self.frame.on {
                return;
            }
            // The hand-off to the editor is the desktop's: the web page has no editor to ask.
            #[cfg(not(target_arch = "wasm32"))]
            let editor_offered = self.editor_target().is_some();
            #[cfg(target_arch = "wasm32")]
            let editor_offered = false;
            let mut open_in_editor = false;
            let notice = match (&self.shown, self.reading_notice()) {
                (None, Some(reading)) => {
                    let notice = Notice::new(self.l10n.message(&reading.title))
                        .icon(&self.look, Icon::ArrowSync)
                        .hint(self.l10n.message(&reading.hint));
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
                            sentence: self.l10n.message(&e.sentence),
                            place: e.place.as_ref().map(|p| self.l10n.message(p)),
                        })
                        .collect();
                    let mut failure = BuildFailure::new(
                        &self.look,
                        self.l10n.text(VIEWER_SLIDES_BUILD_FAILED_TITLE),
                        self.l10n.text(VIEWER_SLIDES_BUILD_FAILED_TITLE__HINT),
                        &rows,
                    );
                    if editor_offered {
                        failure = failure.action(self.l10n.text(VIEWER_SLIDES_OPEN_IN_EDITOR));
                    }
                    open_in_editor = failure.show(ui).1;
                    None
                }
                (Some(_), _) => Some(Notice::new(self.l10n.text(VIEWER_SLIDES_NOT_BUILT_TITLE))),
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
            if self.frame.on {
                return;
            }
            let empty = Notice::new(self.l10n.text(VIEWER_SLIDES_EMPTY_TITLE))
                .icon(&self.look, Icon::SlideText)
                .hint(self.l10n.text(VIEWER_SLIDES_EMPTY_TITLE__HINT));
            ui.add(empty);
            return;
        }
        let options = fonts.options();
        // The zoom keys are the command table's (ZoomIn, ZoomOut, ZoomFit), and so is the
        // slide a swipe moves to (viewer.md 「터치 제스처」). A press selects an element and
        // its words to copy them (viewer.md 「텍스트 선택과 복사」).
        let label = self.slide_label();
        // A slide whose ink is replayed is drawn without it.
        let deck_now = self.replay_deck(&built.deck, self.deck_view.slide);
        let playing = self.preview_drawn();
        let canvas = Canvas::new(&deck_now, self.deck_view.slide, &options)
            .mode(Mode::Read)
            .label(label.as_str())
            .reading(self.settings.announce)
            .without_zoom_keys()
            .fit_margin(self.placement().margin)
            .shadow(SLIDE_SHADOW)
            .touch_pan()
            .ahead();
        // 「모두 재생」 draws the slide's animations at their time; its own picture otherwise.
        let canvas = match &playing {
            Some((timeline, at)) => canvas.playing(Playing::Step { timeline, at }),
            None => canvas,
        };
        let out = canvas.show(ui, &mut self.deck_view.canvas);
        if playing.is_some() {
            self.preview_left_out(self.deck_view.slide, &out.skipped);
        }
        let waiting_fonts = matches!(
            &out.error,
            Some(CanvasError::Render(RenderError::Waiting(_)))
        );
        self.frame.note_drawing(
            DrawnAt {
                show: false,
                slide: self.deck_view.slide,
                step: None,
            },
            out.waiting || out.standing || waiting_fonts,
            out.error.is_none(),
            self.asks_for_fonts(out.error.as_ref()),
        );
        if let Some(t) = out.transform {
            self.frame.shown_scale = Some(f64::from(t.scale * ui.ctx().pixels_per_point()));
        }
        if out.waiting
            && let Some(t) = out.transform
        {
            let size = self
                .deck_view
                .canvas
                .cache()
                .size_ahead(&deck_now, self.deck_view.slide);
            ui.put(t.slide_rect(size), PendingSlide);
        }
        if let (Some(error), Some(t)) = (&out.error, out.transform)
            && !matches!(error, CanvasError::Render(RenderError::Waiting(_)))
        {
            let size = self
                .deck_view
                .canvas
                .cache()
                .size_ahead(&deck_now, self.deck_view.slide);
            let title = self.l10n.text_with(
                VIEWER_SLIDES_FAILED_TITLE,
                &Args::new().number("number", self.deck_view.slide as f64 + 1.0),
            );
            let reason = self.l10n.message(&reason::canvas_error(error));
            ui.add(FailedSlide::new(
                &self.look,
                title,
                reason,
                t.slide_rect(size),
            ));
        }
        if self.deck_view.canvas.zoom == Zoom::Fit
            && let Some(t) = out.transform
        {
            self.fitted = Some(t.scale);
        }
        if !out.fits
            && let Some(t) = out.transform
        {
            let size = self
                .deck_view
                .canvas
                .cache()
                .size_ahead(&deck_now, self.deck_view.slide);
            let scrolled = SlideScrollBars::new(out.response.rect, t.slide_rect(size)).show(ui);
            if scrolled != Vec2::ZERO {
                self.deck_view.canvas.pan += scrolled;
            }
        }
        // A slide waiting for its fonts is not drawn in another face: its card says why, and
        // offers 「받기」 for a group the user has to confirm (viewer.md 「글꼴」).
        if let (Some(CanvasError::Render(RenderError::Waiting(groups))), Some(t)) =
            (&out.error, out.transform)
        {
            let size = self
                .deck_view
                .canvas
                .cache()
                .size_ahead(&deck_now, self.deck_view.slide);
            let groups = groups.clone();
            self.waiting_card(ui, t.slide_rect(size), self.deck_view.slide, &groups, true);
        }
        self.drew(self.deck_view.slide, out.error.as_ref());
        if let Some(t) = out.transform {
            let size = self
                .deck_view
                .canvas
                .cache()
                .size_ahead(&deck_now, self.deck_view.slide);
            let slide_rect = t.slide_rect(size);
            // A drawing tool on takes the presses over the slide; with none (or the part
            // eraser) a press on a stroke picks it, and the strokes drawn and not yet written
            // stay drawn.
            if self.draws() {
                self.draw_over(ui, out.response.rect, slide_rect);
            } else {
                self.normal_ink(ui, &out.response, t);
                self.draw_pending(ui, out.response.rect, slide_rect);
            }
            self.draw_replay(ui, self.deck_view.slide, slide_rect, out.response.rect);
            self.animation_tags(ui, &t);
            // The ink bar and the view bar are the frame's: a host draws its own from the
            // state and runs the tool commands.
            if !self.frame.on {
                let (command, _) = self.show_bars(ui.ctx(), out.response.rect, slide_rect, true);
                if let Some(command) = command {
                    self.run(ui.ctx(), command);
                }
            }
        }
        if !self.frame.on {
            self.slide_menu(ui.ctx(), &out.response);
        }
        // A swipe that starts on the slide turns it, left or up to the next; on a zoomed slide
        // larger than its space the finger scrolls it instead.
        let screen = out.response.rect;
        let swiped = ui.input(|i| self.slide_swipes.read(&i.events, screen));
        // A finger that draws (a drawing tool on, 「터치로 그리기」 on or a pen at work) neither
        // turns the slide nor fits it: its drag is a stroke.
        let by_touch = self.draws() && (self.settings.touch_draw || self.drawing_pen_touch());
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
                self.slide_wheel.read(&i.events, i.time, Pages::Normal)
            } else {
                Vec::new()
            }
        });
        // Over the ruler the wheel turns the ruler and no slide.
        let turns = match self.wheel_on_ruler(ui.ctx()) {
            true => Vec::new(),
            false => turns,
        };
        for turn in turns {
            let command = match turn {
                Turn::Next => Command::NextSlide,
                Turn::Previous => Command::PreviousSlide,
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
                text: self.l10n.text(c.spec().label),
                shortcut: shortcut_text(&self.l10n, *c, notation),
                enabled: self.enabled(*c),
            })
            .collect();
        if let Some(i) = context_menu(&self.look, response, &rows) {
            self.run(ctx, commands[i]);
        }
    }
}
