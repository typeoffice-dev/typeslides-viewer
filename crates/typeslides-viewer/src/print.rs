//! 「인쇄」 (viewer.md 「인쇄」): the dialog that asks what the pages show, the pages composed on
//! paper as one PDF, and that document handed to the app's print host, which shows the system's
//! print window over it (`typecore_app::printing`).
//!
//! The desktop makes the pages off the UI thread from a copy of the presentation as it stood; a
//! page on the web has no such thread and makes them at once. An edit costs a print nothing: the
//! copy shares the build's deck and is made once, when 「인쇄」 is pressed.

use std::slice;

use egui::{Context, Key};
use jiff::ZonedDateTime;
#[cfg(not(target_arch = "wasm32"))]
use typecore_app::export::ExportCause;
#[cfg(not(target_arch = "wasm32"))]
use typecore_app::jobs::JobControl;
use typecore_look::widgets::DialogOutcome;
use typecore_pdf::{PdfOutput, PdfPage};
use typecore_render::RenderError;
use typecore_render::fields::Timestamp;
use typeslides_panels::print::{PrintForm, print_body, print_spec};
use typeslides_render::print::{PrintRun, PrintSetup, PrintShape};
use typeslides_render::{ColourMode, RenderOptions, Rendered};

#[cfg(not(target_arch = "wasm32"))]
use crate::export::cause_of;
use crate::hosts::SlidesDialog;
use crate::pdf::{PageSource, PdfExportError, noticed};
use crate::{VIEWER, Viewer};

/// The index of 「인쇄」 among the dialog's buttons.
const RUN: usize = 1;

impl Viewer {
    /// Whether a print can start: a slide exists and no other print is made or shown.
    pub(crate) fn print_available(&self) -> bool {
        self.slide_count() > 0 && !self.app.is_printing()
    }

    /// Opens 「인쇄」 as it was last answered in this window, or on the paper usual here.
    pub(crate) fn begin_print(&mut self) {
        if !self.print_available() || self.app.hosts().dialogs.current().is_some() {
            return;
        }
        let Some(deck) = self.deck_arc() else {
            return;
        };
        let paper = self.app.usual_paper();
        let form = match self.slides.print.take() {
            Some(form) => form.of(&deck),
            None => PrintForm::new(&deck, paper),
        };
        self.open_slides_dialog(SlidesDialog::Print(form));
    }

    /// Draws 「인쇄」 while it is open, and prints when it is answered.
    pub(crate) fn show_print_dialog(&mut self, ctx: &Context) {
        let Some(SlidesDialog::Print(form)) = self.slides_dialog() else {
            return;
        };
        let mut form = form.clone();
        let Some(deck) = self.deck_arc() else {
            self.app.hosts_mut().dialogs.close();
            return;
        };
        form.follow(&deck);
        let current = self.slides.deck_view.slide;
        let chosen = form.chosen(&deck, current);
        let ready = chosen.as_ref().is_some_and(|slides| !slides.is_empty());
        let (dialogs, look, l10n) = self.app.dialogs_with_look();
        let outcome = dialogs.show(
            ctx,
            look,
            |_| print_spec(l10n, ready),
            |_, ui| print_body(ui, look, l10n, (&deck, current), &mut form),
        );
        let run = match outcome {
            Some(DialogOutcome::Pressed(_, RUN)) => true,
            Some(_) => {
                self.slides.print = Some(form);
                return;
            }
            None => ready && ctx.input(|i| i.key_pressed(Key::Enter)),
        };
        if !run {
            self.slides.dialog = Some(SlidesDialog::Print(form));
            return;
        }
        self.app.hosts_mut().dialogs.close();
        if let Some(slides) = form.chosen(&deck, current) {
            self.submit_print(ctx, slides, form.setup(), form.colour);
        }
        self.slides.print = Some(form);
    }

    /// Makes the pages of `slides` and hands them to the print host.
    fn submit_print(
        &mut self,
        ctx: &Context,
        slides: Vec<usize>,
        setup: PrintSetup,
        colour: ColourMode,
    ) {
        let source = match self.page_source() {
            Ok(source) => source,
            Err(error) => {
                self.app.refuse_print(error.reason());
                return;
            }
        };
        #[cfg(not(target_arch = "wasm32"))]
        let title = self
            .document_name()
            .unwrap_or_else(|| VIEWER.name.to_owned());
        // A page is given a document's bytes and no name for them.
        #[cfg(target_arch = "wasm32")]
        let title = VIEWER.name.to_owned();
        let pages = PrintPages {
            source,
            slides,
            setup,
            colour,
            made_at: now(),
        };
        #[cfg(not(target_arch = "wasm32"))]
        {
            let total = pages.steps();
            self.app
                .start_print(ctx, title, total, move |control| pages.make(control));
        }
        #[cfg(target_arch = "wasm32")]
        match pages.written(&mut |_| true) {
            Ok((output, _)) => {
                self.app.print(title, output.pdf);
                ctx.request_repaint();
            }
            Err((error, _)) => self.app.refuse_print(error.reason()),
        }
    }
}

/// The pages of a print and what draws them, on any thread.
struct PrintPages {
    source: PageSource,
    slides: Vec<usize>,
    setup: PrintSetup,
    colour: ColourMode,
    /// What the date fields of the pages print.
    made_at: Timestamp,
}

/// The time now on this device's clock, in its time zone.
fn now() -> Timestamp {
    let now = ZonedDateTime::now();
    let (date, time) = (now.date(), now.time());
    Timestamp {
        year: i32::from(date.year()),
        month: u32::from(date.month().unsigned_abs()),
        day: u32::from(date.day().unsigned_abs()),
        hour: u32::from(time.hour().unsigned_abs()),
        minute: u32::from(time.minute().unsigned_abs()),
        second: u32::from(time.second().unsigned_abs()),
        weekday: date.weekday().to_monday_zero_offset().unsigned_abs(),
    }
}

/// What a print made, or why it made nothing, with the slide each page shows first.
type Made = Result<(PdfOutput, Vec<usize>), (PdfExportError, Vec<usize>)>;

impl PrintPages {
    #[cfg(not(target_arch = "wasm32"))]
    fn steps(&self) -> usize {
        PrintRun::new(&self.source.deck, &self.slides, self.setup).steps()
    }

    /// The print thread's work: the pages as one PDF.
    #[cfg(not(target_arch = "wasm32"))]
    fn make(&self, control: &JobControl) -> Result<Vec<u8>, ExportCause> {
        let made = self.written(&mut |drawn| control.step(drawn));
        if control.cancelled() {
            return Err(ExportCause::Interrupted);
        }
        match made {
            Ok((output, _)) => Ok(output.pdf),
            Err((error, shown)) => Err(cause_of(&error, |page| {
                shown.get(page.checked_sub(1)?).copied()
            })),
        }
    }

    /// The pages drawn step by step and written as one PDF document; `step` is told how many
    /// steps are drawn and answers whether to go on.
    fn written(&self, step: &mut dyn FnMut(usize) -> bool) -> Made {
        let options = RenderOptions {
            colour: self.colour,
            timestamp: Some(self.made_at),
            ..self.source.fonts.options()
        };
        let run = PrintRun::new(&self.source.deck, &self.slides, self.setup);
        let mut drawn: Vec<Rendered> = Vec::new();
        let mut shown: Vec<usize> = Vec::new();
        for at in 0..run.steps() {
            let slides = run.slides_of(at);
            let first = slides.first().copied().unwrap_or_default();
            let pages = match run.draw(at, &options) {
                Err(RenderError::Waiting(groups)) => self.with_notices(at, &options, groups),
                pages => pages,
            };
            let pages = match pages {
                Ok(pages) => pages,
                Err(error) => {
                    return Err((
                        PdfExportError::Render {
                            slide: first,
                            error,
                        },
                        shown,
                    ));
                }
            };
            shown.extend(pages.iter().map(|_| first));
            drawn.extend(pages);
            if !step(at + 1) {
                return Err((PdfExportError::Cancelled, shown));
            }
        }
        let pages: Vec<PdfPage<'_>> = drawn
            .iter()
            .map(|page| PdfPage::new(&page.list, page.faces.as_slice()))
            .collect();
        match self.source.written(&pages) {
            Ok(output) => Ok((output, shown)),
            Err(error) => Err((error, shown)),
        }
    }

    /// Step `at` with the notice in the place of each of its slides whose text, or whose note
    /// where notes are printed, waits for a font group not fetched; `groups` are the groups
    /// waited for when no slide of it does.
    fn with_notices(
        &self,
        at: usize,
        options: &RenderOptions<'_>,
        groups: Vec<String>,
    ) -> Result<Vec<Rendered>, RenderError> {
        let run = PrintRun::new(&self.source.deck, &self.slides, self.setup);
        // A slide of a handout is read alone, without the words of the handout master.
        let alone = PrintSetup {
            shape: match self.setup.shape {
                PrintShape::Handouts(slides) if slides.a_page().is_some() => PrintShape::Slides,
                shape => shape,
            },
            ..self.setup
        };
        let waits = |slide: &usize| {
            let drawn = PrintRun::new(&self.source.deck, slice::from_ref(slide), alone);
            matches!(drawn.draw(0, options), Err(RenderError::Waiting(_)))
        };
        let waiting: Vec<usize> = run.slides_of(at).iter().copied().filter(waits).collect();
        match noticed(&self.source.deck, &waiting, &self.source.notices) {
            Some(deck) if !waiting.is_empty() => {
                PrintRun::new(&deck, &self.slides, self.setup).draw(at, options)
            }
            _ => Err(RenderError::Waiting(groups)),
        }
    }
}
