//! What the viewer shows of the font groups a presentation needs (viewer.md 「글꼴」): the
//! confirmation bar 「글꼴 받기 확인」, the bar while a group is fetched 「글꼴 받는 중」, the
//! failure bar, the status bar's 「받지 않은 글꼴 n」 and 「글꼴 받는 중 n%」, the card in the
//! place of a slide that waits, and the question before a show or a PDF export
//! 「받지 않은 글꼴이 있습니다」. The fetching itself is [`crate::font_fetch`]'s.
//!
//! The groups a presentation needs are read from what the slides drawn so far recorded
//! ([`crate::font_report::FontReport::waiting`]), so a slide not drawn yet adds its groups once
//! it is drawn.

#[cfg(not(target_arch = "wasm32"))]
use std::sync::Arc;

use egui::{Context, Rect, Response, Ui};
use slideglance_font::WaitingGroup;
use typecore_canvas::CanvasError;
use typecore_l10n::{Args, Key, Localizer, Message};
use typecore_look::widgets::{
    DialogButton, DialogKind, DialogOutcome, DialogSpec, Label, StatusSegment, StatusState, Tone,
};
use typecore_look::{Icon, Look};
use typecore_panels::keys::VIEWER_REASON_SLIDE_WAITING;
use typecore_render::RenderError;

use crate::App;
use crate::dispatch::DispatchCore;
use crate::font_fetch::FetchFailure;
use crate::font_fetch::FontPlace;
#[cfg(not(target_arch = "wasm32"))]
use crate::font_fetch::FontTransport;
use crate::font_fetch::{FontDownloads, fetch_reason};
use crate::font_store::FontStore;
use crate::hooks::AppHooks;
use crate::hosts::ViewerDialog;
use crate::keys;
use crate::texts::AppTexts;
use typecore_commands::Command as SharedCommand;
use typecore_commands::CoreCommand;
use typecore_look::widgets::FailedPage;

/// The answer to the question before a show or a PDF export that waits for font groups.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontChoice {
    /// 「그대로 시작」: run what waited without the groups.
    Anyway,
    /// 「받고 시작」: fetch the groups, then run it.
    Fetch,
}

/// The bar the font groups call for now.
pub enum FontBar {
    /// A group the presentation needs was not fetched: 「받기」 · 「나중에」.
    Confirm(Message),
    /// A group is being fetched, this share done: 「취소」.
    Fetching(Message, f32),
    /// A group could not be fetched: 「다시 시도」.
    Failed(Message),
}

/// A megabyte as the screens count it.
const MB: f64 = 1_000_000.0;

/// `bytes` in megabytes to one decimal, as the screens write sizes.
fn megabytes(bytes: u64) -> f64 {
    (bytes as f64 / MB * 10.0).round() / 10.0
}

/// The localized name of the group `id` (viewer.md 「설정」 글꼴 묶음 표).
#[must_use]
pub fn group_name(id: &str) -> Option<Key> {
    Some(match id {
        "base" => keys::VIEWER_FONTS_SET_BASE,
        "sans-kr" => keys::VIEWER_FONTS_SET_SANS_KR,
        "sans-jp" => keys::VIEWER_FONTS_SET_SANS_JP,
        "sans-sc" => keys::VIEWER_FONTS_SET_SANS_SC,
        "sans-tc" => keys::VIEWER_FONTS_SET_SANS_TC,
        "serif-kr" => keys::VIEWER_FONTS_SET_SERIF_KR,
        "serif-jp" => keys::VIEWER_FONTS_SET_SERIF_JP,
        "serif-sc" => keys::VIEWER_FONTS_SET_SERIF_SC,
        "serif-tc" => keys::VIEWER_FONTS_SET_SERIF_TC,
        _ => return None,
    })
}

/// The repository `base` names when it is on GitHub (`owner/name`), read from its address.
fn github_repo(base: &str) -> Option<String> {
    let url = url::Url::parse(base).ok()?;
    if !matches!(url.host_str()?, "raw.githubusercontent.com" | "github.com") {
        return None;
    }
    let mut parts = url.path_segments()?.filter(|p| !p.is_empty());
    Some(format!("{}/{}", parts.next()?, parts.next()?))
}

/// Where `base` is, as a sentence says it: the repository on GitHub with the address, or the
/// address alone.
fn address_message(base: &str) -> Message {
    match github_repo(base) {
        Some(repo) => Message::new(
            keys::VIEWER_FONTS_PLACE_GITHUB,
            Args::new().text("repo", repo).text("address", base),
        ),
        None => Message::new(
            keys::VIEWER_FONTS_PLACE_ADDRESS,
            Args::new().text("address", base),
        ),
    }
}

/// `first` and how many more places there are.
fn with_more(first: Message, more: usize) -> Message {
    Message::new(
        keys::VIEWER_FONTS_PLACE_MORE,
        Args::new()
            .message("first", first)
            .number("more", more as f64),
    )
}

/// Where a font set is downloaded from, as the sentences say it: the base address of its
/// files (no file name, query or credentials) and what it is, the repository on GitHub, the
/// mirror the app data names, or the server of the page the viewer runs in.
#[must_use]
pub fn place_message(place: &FontPlace) -> Message {
    match place {
        FontPlace::Lock(bases) => match bases.split_first() {
            Some((first, rest)) => with_more(address_message(first), rest.len()),
            None => Message::from(keys::VIEWER_FONTS_PLACE_UNKNOWN),
        },
        FontPlace::Mirror(base) => Message::new(
            keys::VIEWER_FONTS_PLACE_MIRROR,
            Args::new().text("address", base),
        ),
        FontPlace::Page(Some(base)) => Message::new(
            keys::VIEWER_FONTS_PLACE_PAGE,
            Args::new().text("address", base),
        ),
        FontPlace::Page(None) => Message::from(keys::VIEWER_FONTS_PLACE_PAGE_BARE),
    }
}

/// [`place_message`] naming each repository once instead of each folder, for the settings
/// page, which lists the folders' addresses under it.
#[must_use]
pub fn place_summary(place: &FontPlace) -> Message {
    let FontPlace::Lock(bases) = place else {
        return place_message(place);
    };
    let mut kinds: Vec<(String, Message)> = Vec::new();
    for base in bases {
        let (key, message) = match github_repo(base) {
            Some(repo) => (
                repo.clone(),
                Message::new(
                    keys::VIEWER_FONTS_PLACE_REPO,
                    Args::new().text("repo", repo),
                ),
            ),
            None => (
                base.clone(),
                Message::new(
                    keys::VIEWER_FONTS_PLACE_ADDRESS,
                    Args::new().text("address", base),
                ),
            ),
        };
        if !kinds.iter().any(|(held, _)| *held == key) {
            kinds.push((key, message));
        }
    }
    let mut kinds = kinds.into_iter().map(|(_, m)| m);
    match kinds.next() {
        Some(first) => with_more(first, kinds.count()),
        None => Message::from(keys::VIEWER_FONTS_PLACE_UNKNOWN),
    }
}

/// The arguments every group sentence takes: its id (which Korean picks a particle by), its
/// name, its size and the place it is downloaded from.
fn group_args(id: &str, bytes: u64, place: Message) -> Args {
    let args = Args::new()
        .text("set", id)
        .number("size", megabytes(bytes))
        .message("place", place);
    match group_name(id) {
        Some(key) => args.message("name", Message::from(key)),
        None => args.text("name", id),
    }
}

/// The slide numbers of `slides` (indices from 0) as the sentences list them: 「4 · 9」.
fn slide_numbers(slides: &[usize]) -> String {
    slides
        .iter()
        .map(|i| (i + 1).to_string())
        .collect::<Vec<_>>()
        .join(" · ")
}

impl App {
    /// Reads the app font set through `store`, which holds the essential groups and keeps
    /// the groups fetched on confirmation ([`crate::font_store`]); the app makes its
    /// [`slideglance_font::AppFonts`] over the same store ([`App::set_app_fonts`]).
    pub fn set_font_store(&mut self, store: FontStore) {
        self.font_downloads.set_store(store);
    }

    /// Fetches the groups the user confirms through `transport` (desktop).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn set_font_transport(&mut self, transport: Arc<dyn FontTransport>) {
        self.font_downloads.set_transport(transport);
    }

    /// The font fetching: what 설정 › 글꼴 lists and what the web page fetches.
    #[must_use]
    pub fn font_downloads(&self) -> &FontDownloads<&'static str> {
        &self.font_downloads
    }

    /// The font fetching, for the web page to report what it fetched.
    pub fn font_downloads_mut(&mut self) -> &mut FontDownloads<&'static str> {
        &mut self.font_downloads
    }

    /// Where the group `id` is downloaded from: what the lock, the mirror or the page names.
    fn group_place(&self, id: &str) -> FontPlace {
        group_place(&self.font_downloads, id)
    }

    /// The size of the group `id`, from the lock.
    fn group_bytes(&self, id: &str) -> u64 {
        group_bytes(&self.font_downloads, id)
    }

    /// Whether `error` is a slide waiting for groups the user is asked to fetch: one of them
    /// is missing and none is being fetched.
    pub fn asks_for_fonts(&self, error: Option<&CanvasError>) -> bool {
        asks_for_fonts(&self.font_downloads, error)
    }
}

/// The title, width and buttons of the question before a show or a PDF export.
/// `export` says the export waits, else a show.
pub fn fonts_spec(l10n: &Localizer, export: bool) -> DialogSpec {
    let (anyway, download) = match !export {
        true => (
            keys::VIEWER_FONTS_CONFIRM_START,
            keys::VIEWER_FONTS_CONFIRM_DOWNLOAD_START,
        ),
        false => (
            keys::VIEWER_FONTS_CONFIRM_EXPORT,
            keys::VIEWER_FONTS_CONFIRM_DOWNLOAD_EXPORT,
        ),
    };
    DialogSpec {
        title: l10n.text(keys::VIEWER_FONTS_CONFIRM_TITLE),
        kind: DialogKind::Question,
        buttons: vec![
            DialogButton::secondary(l10n.text(keys::VIEWER_FONTS_CANCEL)),
            DialogButton::secondary(l10n.text(anyway)),
            DialogButton::primary(l10n.text(download)),
        ],
    }
}

/// The question's body: which slides need which group and where it is downloaded from, and
/// what starting without it shows.
pub(crate) fn fonts_body(
    ui: &mut Ui,
    (l10n, texts): (&Localizer, &AppTexts),
    missing: &[(WaitingGroup, FontPlace)],
) {
    let mut slides: Vec<usize> = Vec::new();
    for (group, place) in missing {
        // The sentence names the place; the address stands on a line of its own under it.
        let args = group_args(&group.group, group.bytes, place_summary(place))
            .text("slides", slide_numbers(&group.slides))
            .number("count", group.slides.len() as f64);
        ui.add(Label::new(l10n.text_with(texts.fonts_confirm_message, &args)).wrap());
        let addresses = Args::new().text("addresses", place.bases().join("\n"));
        ui.add(
            Label::new(l10n.text_with(keys::VIEWER_FONTS_CONFIRM_ADDRESSES, &addresses))
                .tone(Tone::Secondary)
                .wrap(),
        );
        slides.extend(&group.slides);
    }
    slides.sort_unstable();
    slides.dedup();
    let hint = l10n.text_with(
        texts.fonts_confirm_hint,
        &Args::new().number("count", slides.len() as f64),
    );
    ui.add(Label::new(hint).tone(Tone::Secondary).wrap());
}

/// Whether `error` is a slide waiting for groups the user is asked to fetch, as `downloads`
/// stand: one of them is missing and none is being fetched.
pub fn asks_for_fonts(
    downloads: &FontDownloads<&'static str>,
    error: Option<&CanvasError>,
) -> bool {
    let Some(CanvasError::Render(RenderError::Waiting(groups))) = error else {
        return false;
    };
    let missing = groups.iter().any(|g| downloads.missing(g));
    let fetching = downloads
        .progress()
        .is_some_and(|(g, _, _)| groups.iter().any(|m| *m == g));
    missing && !fetching
}

/// The card in the place of slide `index`, over `rect`, which failed waiting for `groups`, in
/// `look` and `l10n` as `downloads` and the app fonts' `problem` stand: that a group was not
/// fetched, with 「받기」 when `offer` (the normal view; a show only says it), that it is being
/// fetched, or that the app's own faces are still on their way (web). Answers the card's
/// response and whether 「받기」 was pressed.
pub fn waiting_card(
    ui: &mut Ui,
    (look, l10n, texts): (&Look, &Localizer, &AppTexts),
    (downloads, problem): (&FontDownloads<&'static str>, Option<&Message>),
    (rect, index, groups): (Rect, usize, &[String]),
    offer: bool,
) -> (Response, bool) {
    let number = Args::new().number("number", (index + 1) as f64);
    let missing: Vec<&String> = groups.iter().filter(|g| downloads.missing(g)).collect();
    let fetching = downloads
        .progress()
        .is_some_and(|(g, _, _)| missing.iter().any(|m| *m == g));
    let card = if missing.is_empty() || fetching {
        // The faces are on their way: the app's own on the web, or the group being fetched.
        match problem {
            Some(_) if missing.is_empty() => FailedPage::new(
                look,
                l10n.text_with(texts.fonts_missing_title, &number),
                l10n.text(VIEWER_REASON_SLIDE_WAITING),
                rect,
            ),
            _ => FailedPage::new(
                look,
                l10n.text(texts.fonts_downloading_title),
                l10n.text_with(texts.fonts_downloading_title_hint, &number),
                rect,
            ),
        }
        .icon(Icon::TextFont)
    } else {
        let group = missing[0];
        let args = group_args(
            group,
            group_bytes(downloads, group),
            place_message(&group_place(downloads, group)),
        )
        .number("number", (index + 1) as f64);
        let card = FailedPage::new(
            look,
            l10n.text_with(texts.fonts_missing_title, &number),
            l10n.text_with(texts.fonts_missing_title_hint, &args),
            rect,
        )
        .icon(Icon::TextFont);
        match offer {
            true => card.action(l10n.text(keys::VIEWER_FONTS_DOWNLOAD)),
            false => card,
        }
    };
    card.show(ui)
}

/// Where the group `id` is fetched from, as `downloads` know it.
fn group_place(downloads: &FontDownloads<&'static str>, id: &str) -> FontPlace {
    downloads
        .place_of(id)
        .unwrap_or_else(|| FontPlace::Lock(Vec::new()))
}

/// The size of the group `id`, from the lock `downloads` read.
fn group_bytes(downloads: &FontDownloads<&'static str>, id: &str) -> u64 {
    downloads
        .store()
        .and_then(|s| s.group(id))
        .map_or(0, |g| g.bytes)
}

/// The app's code of this module, written over what the product hands it ([`AppHooks`]).
pub trait FontsUiCore: AppHooks {
    /// The groups the slides asked for so far wait for that the app fetches on confirmation and
    /// has not fetched, each with its slides (ascending) and its size, in the order the lock
    /// lists the groups.
    #[must_use]
    fn missing_fonts(&self) -> Vec<WaitingGroup> {
        let Some(store) = self.app().font_downloads.store() else {
            return Vec::new();
        };
        let mut missing: Vec<WaitingGroup> = store
            .groups()
            .iter()
            .filter(|g| self.app().font_downloads.missing(&g.id))
            .map(|g| WaitingGroup {
                group: g.id.clone(),
                bytes: g.bytes,
                slides: Vec::new(),
            })
            .collect();
        self.fonts_waited_for(&mut |index, groups| {
            for row in missing.iter_mut().filter(|m| groups.contains(&m.group)) {
                row.slides.push(index);
            }
        });
        missing.retain_mut(|m| {
            m.slides.sort_unstable();
            m.slides.dedup();
            !m.slides.is_empty()
        });
        missing
    }

    /// Fetches every group the presentation needs and has not fetched (「받기」).
    fn fetch_missing_fonts(&mut self) {
        let groups: Vec<String> = self
            .missing_fonts()
            .iter()
            .map(|w| w.group.clone())
            .collect();
        self.app_mut()
            .font_downloads
            .fetch(groups.iter().map(String::as_str));
    }

    /// Takes what the fetching did since the last frame: builds again when a group arrived,
    /// which lays out again only the text that waited for it, and runs what waited for the
    /// groups (「받고 시작」 · 「받고 내보내기」).
    fn poll_fonts(&mut self, ctx: &Context) {
        #[cfg(not(target_arch = "wasm32"))]
        let polled = self.app_mut().font_downloads.poll(ctx);
        #[cfg(target_arch = "wasm32")]
        let polled = self.app_mut().font_downloads.poll();
        if polled.arrived {
            self.fonts_arrived();
        }
        if self.app_mut().font_downloads.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        if let Some(command) = polled.after.and_then(|id| self.command_of(id)) {
            self.app_mut().fonts_asked = true;
            self.run_after(ctx, command);
        }
    }

    /// A group arrived from the web page: builds again, as [`Viewer::poll_fonts`] does on the
    /// desktop. Answers whether it was the group being fetched.
    fn font_group_ended(&mut self, group: &str, end: Result<(), FetchFailure>) -> bool {
        let arrived = self.app_mut().font_downloads.ended(group, end);
        if arrived {
            self.fonts_arrived();
        }
        arrived
    }

    /// The bar the font groups call for: the failure, the group being fetched, or the
    /// confirmation while a group the presentation needs was not fetched and 「나중에」 was not
    /// pressed.
    fn font_bar(&self) -> Option<FontBar> {
        let texts = self.app().texts;
        if let Some((group, why)) = self.app().font_downloads.failure() {
            let bytes = self.app().group_bytes(group);
            let args = group_args(group, bytes, place_message(&self.app().group_place(group)))
                .message("reason", fetch_reason(why));
            return Some(FontBar::Failed(Message::new(
                keys::VIEWER_FONTS_FAILED_MESSAGE,
                args,
            )));
        }
        if let Some((group, received, total)) = self.app().font_downloads.progress() {
            let args = group_args(group, total, place_message(&self.app().group_place(group)))
                .number("received", megabytes(received))
                .number("total", megabytes(total));
            let share = match total {
                0 => 0.0,
                _ => (received as f64 / total as f64) as f32,
            };
            return Some(FontBar::Fetching(
                Message::new(keys::VIEWER_FONTS_DOWNLOADING_MESSAGE, args),
                share,
            ));
        }
        // The question before a show or a PDF says the same: the bar stands aside while it is open.
        let asked = matches!(
            self.app().hosts.dialogs.current(),
            Some(ViewerDialog::Fonts(_))
        );
        if self.app().font_downloads.later || self.app().font_downloads.busy() || asked {
            return None;
        }
        let first = self.missing_fonts().into_iter().next()?;
        let args = group_args(
            &first.group,
            first.bytes,
            place_message(&self.app().group_place(&first.group)),
        )
        .text("slides", slide_numbers(&first.slides))
        .number("count", first.slides.len() as f64);
        Some(FontBar::Confirm(Message::new(
            texts.fonts_download_message,
            args,
        )))
    }

    /// 「글꼴 받는 중 n%」 while a group is fetched, else 「받지 않은 글꼴 n」 while the
    /// presentation needs groups not fetched; answers the latter's response, whose press brings
    /// the confirmation bar back.
    fn fonts_status(&self, ui: &mut Ui) -> Option<Response> {
        if let Some((_, received, total)) = self.app().font_downloads.progress() {
            let percent = match total {
                0 => 0,
                _ => (received.saturating_mul(100) / total).min(100),
            };
            let text = self.app().l10n.text_with(
                keys::VIEWER_STATUS_FONTS_DOWNLOADING,
                &Args::new().number("percent", percent as f64),
            );
            ui.add(self.app().indicator(StatusSegment::indicator(
                &self.app().look,
                Icon::ArrowDownload,
                text,
            )));
            return None;
        }
        let count = self.missing_fonts().len();
        if count == 0 {
            return None;
        }
        let text = self.app().l10n.text_with(
            keys::VIEWER_STATUS_FONTS_MISSING,
            &Args::new().number("count", count as f64),
        );
        Some(
            ui.add(
                self.app()
                    .indicator(StatusSegment::indicator(
                        &self.app().look,
                        Icon::TextFont,
                        text,
                    ))
                    .clickable(true)
                    .state(StatusState::Accent),
            ),
        )
    }

    /// The card in the place of slide `index`, over `rect`, which failed waiting for
    /// `groups` ([`waiting_card`]); its 「받기」 fetches them.
    fn waiting_card(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        index: usize,
        groups: &[String],
        offer: bool,
    ) -> Response {
        let app = self.app();
        let (response, pressed) = waiting_card(
            ui,
            (&app.look, &app.l10n, app.texts),
            (&app.font_downloads, app.fonts_problem.as_ref()),
            (rect, index, groups),
            offer,
        );
        if pressed {
            self.fetch_missing_fonts();
        }
        response
    }

    /// Asks before a show or a PDF export while the presentation needs groups not fetched
    /// (「받지 않은 글꼴이 있습니다」); answers whether the question was opened, in which case
    /// `after` waits for its answer.
    fn ask_fonts_before(&mut self, command: SharedCommand<Self::Command>) -> bool {
        if std::mem::take(&mut self.app_mut().fonts_asked) || self.missing_fonts().is_empty() {
            return false;
        }
        let id = self.command_spec(command).id;
        self.app_mut().hosts.dialogs.open(ViewerDialog::Fonts(id));
        true
    }

    /// Draws the question before a show or a PDF export while it is open, and acts on the
    /// answer: 「취소」 closes it, 「그대로 시작」 runs what waited, 「받고 시작」 fetches the
    /// groups and runs it once they arrived.
    fn show_fonts_dialog(&mut self, ctx: &Context) {
        let Some(after) = (match self.app().hosts.dialogs.current() {
            Some(ViewerDialog::Fonts(id)) => self.command_of(id),
            _ => None,
        }) else {
            return;
        };
        let missing: Vec<(WaitingGroup, FontPlace)> = self
            .missing_fonts()
            .into_iter()
            .map(|w| {
                let place = self.app().group_place(&w.group);
                (w, place)
            })
            .collect();
        let export = after == SharedCommand::Core(CoreCommand::ExportPdf);
        let app = self.app_mut();
        let (look, l10n, texts) = (&app.look, &app.l10n, app.texts);
        let outcome = app.hosts.dialogs.show(
            ctx,
            look,
            |_| fonts_spec(l10n, export),
            |_, ui| fonts_body(ui, (l10n, texts), &missing),
        );
        match outcome {
            Some(DialogOutcome::Pressed(_, 1)) => self.answer_fonts(ctx, after, FontChoice::Anyway),
            Some(DialogOutcome::Pressed(_, 2)) => self.answer_fonts(ctx, after, FontChoice::Fetch),
            _ => {}
        }
    }

    /// Acts on the answer to the question before a show or a PDF export: `Anyway` runs what
    /// waited, `Fetch` fetches the groups and runs it once they arrived.
    fn answer_fonts(
        &mut self,
        ctx: &Context,
        after: SharedCommand<Self::Command>,
        choice: FontChoice,
    ) {
        match choice {
            FontChoice::Anyway => {
                self.app_mut().fonts_asked = true;
                self.run_after(ctx, after);
            }
            FontChoice::Fetch => {
                let groups: Vec<String> = self
                    .missing_fonts()
                    .iter()
                    .map(|w| w.group.clone())
                    .collect();
                let id = self.command_spec(after).id;
                self.app_mut()
                    .font_downloads
                    .fetch_then(groups.iter().map(String::as_str), id);
            }
        }
    }

    fn run_after(&mut self, ctx: &Context, after: SharedCommand<Self::Command>) {
        match after {
            SharedCommand::Core(CoreCommand::ExportPdf) => self.after_pdf(ctx),
            command => {
                self.run(ctx, command);
            }
        }
    }

    /// Goes on with the PDF export that waited for the font groups: the command runs, or in a
    /// frameless viewer the host is told it may export ([`App::take_pdf_ready`]).
    fn after_pdf(&mut self, ctx: &Context) {
        match self.export_waits_for_host() {
            true => {}
            false => {
                self.run(ctx, SharedCommand::Core(CoreCommand::ExportPdf));
            }
        }
    }
}

impl<H: AppHooks + ?Sized> FontsUiCore for H {}
