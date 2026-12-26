//! The deck exported to PDF through `typecore-pdf`: one page a slide at the slide's size,
//! the deck's sections as bookmarks, the slides the deck hides left out unless asked for.
//!
//! An export is not an edit: it draws every slide it exports once, outside the canvas's
//! cache (which keeps a few slides and draws them with their words' geometry), and holds
//! their drawings until the document is written. The bytes depend on the deck and the fonts
//! alone: the document carries `typecore_pdf::PdfDate::FIXED`, never the clock.

use std::fmt;
use std::sync::Arc;

use typecore_color::Rgb;
use typecore_font::{AppFonts, FontStyle};
use typecore_l10n::{Args, Language, Localizer, Message};
use typecore_look::fonts::{LATIN, cjk_first};
use typecore_look::palette::LIGHT;
use typecore_look::{Icon, IconSize};
use typecore_panels::unshown::unshown_words;
use typecore_pdf::{PdfError, PdfOptions, PdfOutput, PdfPage, UnshownMark, export};
use typecore_render::RenderError;
use typeslides_canvas::DeckFonts;
use typeslides_model::deck::{Deck, Slide};
use typeslides_model::read_part;
use typeslides_model::schema::p;
use typeslides_panels::SlidesShownOf;
use typeslides_render::{Rendered, render_slide};

use crate::keys::VIEWER_FONTS_MISSING_TITLE;
use crate::{Viewer, keys, reason, shown_in_show};
use typecore_app::keys::APP_PDF_FAILURE;

/// Why the deck could not be exported.
#[derive(Debug)]
pub enum PdfExportError {
    /// No deck is open, or the one open has not built.
    NotBuilt,
    /// The deck's faces could not be read.
    Fonts(String),
    /// The renderer refused this slide, from 0.
    Render { slide: usize, error: RenderError },
    /// The PDF backend refused the pages.
    Pdf(PdfError),
    /// The export was stopped before it ended.
    Cancelled,
}

impl fmt::Display for PdfExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PdfExportError::NotBuilt => write!(f, "no deck has built"),
            PdfExportError::Fonts(e) => write!(f, "the deck's faces: {e}"),
            PdfExportError::Render { slide, error } => write!(f, "slide {}: {error}", slide + 1),
            PdfExportError::Pdf(e) => write!(f, "{e}"),
            PdfExportError::Cancelled => write!(f, "the export was stopped"),
        }
    }
}

impl std::error::Error for PdfExportError {}

/// The slides of `deck` an export takes: every slide the deck does not hide, and the hidden
/// ones too when `hidden`, in deck order.
pub(crate) fn exported_slides(deck: &Deck, hidden: bool) -> Vec<usize> {
    (0..deck.slides.len())
        .filter(|i| hidden || shown_in_show(deck, *i))
        .collect()
}

/// What a page says in place of a slide whose text waits for a font group not fetched
/// (viewer.md 「글꼴」 쇼나 PDF 앞의 확인): 「글꼴이 없어 슬라이드 n을 그리지 않았습니다」 for each
/// slide, in the UI language, set in that language's UI face.
#[derive(Clone, Debug)]
pub(crate) struct Notices {
    typeface: &'static str,
    /// The notice of each slide of the deck, by index.
    titles: Vec<String>,
}

impl Notices {
    /// The notices of a deck of `count` slides in the language of `l10n`.
    pub(crate) fn of(l10n: &Localizer, count: usize) -> Self {
        let titles = (0..count)
            .map(|i| {
                l10n.text_with(
                    VIEWER_FONTS_MISSING_TITLE,
                    &Args::new().number("number", (i + 1) as f64),
                )
                .as_str()
                .to_owned()
            })
            .collect();
        let typeface = match l10n.language() {
            Language::Korean => "Noto Sans CJK KR",
            _ => "Selawik",
        };
        Notices { typeface, titles }
    }
}

/// `text` with the characters XML gives a meaning escaped.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Puts the page that stands in for the slides of `deck` at `indexes` in their places: the
/// slide's size, white, without its master's shapes, `notices`' sentence centred in 28 points;
/// `None` when such a page cannot be made.
pub(crate) fn noticed(deck: &Deck, indexes: &[usize], notices: &Notices) -> Option<Deck> {
    let mut copy = deck.clone();
    for &index in indexes {
        copy.slides[index] = Arc::new(notice(deck, index, notices)?);
    }
    Some(copy)
}

/// The page that stands in for slide `index` of `deck`.
fn notice(deck: &Deck, index: usize, notices: &Notices) -> Option<Slide> {
    let size = deck.presentation.sld_sz.as_deref();
    let cx = size.and_then(|s| s.cx).map_or(12_192_000, |e| e.0);
    let cy = size.and_then(|s| s.cy).map_or(6_858_000, |e| e.0);
    let title = notices.titles.get(index).map_or("", String::as_str);
    let face = notices.typeface;
    let xml = format!(
        concat!(
            r#"<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" "#,
            r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" showMasterSp="0">"#,
            r#"<p:cSld><p:bg><p:bgPr><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill>"#,
            r#"<a:effectLst/></p:bgPr></p:bg><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/>"#,
            r#"<p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/><p:sp><p:nvSpPr>"#,
            r#"<p:cNvPr id="2" name="notice"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>"#,
            r#"<p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr>"#,
            r#"<p:txBody><a:bodyPr wrap="square" anchor="ctr"/><a:p><a:pPr algn="ctr"/>"#,
            r#"<a:r><a:rPr sz="2800"><a:solidFill><a:srgbClr val="242424"/></a:solidFill>"#,
            r#"<a:latin typeface="{face}"/><a:ea typeface="{face}"/></a:rPr><a:t>{title}</a:t></a:r>"#,
            r#"</a:p></p:txBody></p:sp></p:spTree></p:cSld></p:sld>"#
        ),
        cx = cx,
        cy = cy,
        face = face,
        title = escaped(title),
    );
    let slide = read_part::<p::Slide>(xml.as_bytes()).ok()?;
    let stood = deck.slides.get(index)?;
    Some(Slide {
        slide,
        rels: Vec::new(),
        notes: None,
        comments: Vec::new(),
        legacy_comments: Vec::new(),
        theme_override: None,
        key: stood.key.clone(),
        layout: stood.layout.clone(),
    })
}

/// How the PDF marks a picture that cannot be shown inside its box: the shared words in the UI
/// `language`, set in the face the app ships for that language's UI (Noto Sans CJK KR for
/// Korean and English, `typecore_look::fonts::cjk_first`, else Selawik), and the look's
/// picture-off icon in the mark's ink. `None` when the app's font set reads neither face.
pub(crate) fn unshown_mark(
    app: Option<&Arc<AppFonts>>,
    language: Language,
    l10n: &Localizer,
) -> Option<UnshownMark> {
    let app = app?;
    let face = app
        .face(cjk_first(language), FontStyle::default())
        .or_else(|| app.face(LATIN, FontStyle::default()))?;
    let (grid, svg) = Icon::ImageOff.design(IconSize::S14);
    let ink = LIGHT.unshown_icon;
    Some(UnshownMark {
        words: unshown_words(l10n).to_string(),
        face,
        icon: UnshownMark::icon_from_svg(svg, f64::from(grid)),
        ink: Rgb::new(ink.r(), ink.g(), ink.b()),
    })
}

/// What draws the pages of a document from the presentation as it stands, on any thread: the
/// build's deck and the faces its words are drawn in, both shared with the window, so taking it
/// copies nothing and an edit made meanwhile leaves it as it was.
pub(crate) struct PageSource {
    pub(crate) deck: Arc<Deck>,
    pub(crate) fonts: DeckFonts,
    /// What a page says in place of a slide waiting for a font group not fetched.
    pub(crate) notices: Notices,
    /// How a picture that cannot be shown is marked in its box.
    unshown: Option<UnshownMark>,
}

impl PageSource {
    /// `pages` written as one PDF document.
    pub(crate) fn written(&self, pages: &[PdfPage<'_>]) -> Result<PdfOutput, PdfExportError> {
        let options = PdfOptions {
            unshown: self.unshown.clone(),
            ..PdfOptions::default()
        };
        export(pages, &options).map_err(PdfExportError::Pdf)
    }
}

/// The deck's `slides` drawn, one page each, and written as one PDF document. A slide whose
/// text waits for a font group not fetched is drawn as the page the notices say in its place.
/// `step` is told how many slides are drawn after each one and answers whether to go on.
///
/// # Errors
///
/// [`PdfExportError::Render`] for a slide the renderer refuses, [`PdfExportError::Pdf`] when
/// the pages cannot be written, [`PdfExportError::Cancelled`] when `step` stops the export.
pub(crate) fn build_pdf(
    source: &PageSource,
    slides: &[usize],
    step: &mut dyn FnMut(usize) -> bool,
) -> Result<PdfOutput, PdfExportError> {
    let deck = source.deck.as_ref();
    let options = source.fonts.options();
    let mut drawn: Vec<(usize, Rendered)> = Vec::with_capacity(slides.len());
    for &i in slides {
        let rendered = match render_slide(deck, i, &options) {
            Err(waiting @ RenderError::Waiting(_)) => match noticed(deck, &[i], &source.notices) {
                Some(copy) => render_slide(&copy, i, &options),
                None => Err(waiting),
            },
            other => other,
        }
        .map_err(|error| PdfExportError::Render { slide: i, error })?;
        drawn.push((i, rendered));
        if !step(drawn.len()) {
            return Err(PdfExportError::Cancelled);
        }
    }
    let section = |i: usize| {
        let key = &deck.slides[i].key;
        deck.sections
            .iter()
            .find(|s| s.slides.contains(key))
            .map(|s| s.name.as_str())
    };
    let pages: Vec<PdfPage<'_>> = drawn
        .iter()
        .map(|(i, r)| PdfPage {
            section: section(*i),
            ..PdfPage::new(&r.list, r.faces.as_slice())
        })
        .collect();
    source.written(&pages)
}

impl PdfExportError {
    /// The sentence that says why, in the UI language: never the error's own text.
    #[must_use]
    pub fn reason(&self) -> Message {
        match self {
            PdfExportError::NotBuilt | PdfExportError::Pdf(PdfError::NoPages) => {
                Message::from(keys::VIEWER_REASON_PDF_NO_SLIDES)
            }
            PdfExportError::Fonts(_) => Message::from(keys::VIEWER_REASON_DECK_FONT),
            PdfExportError::Cancelled => Message::from(keys::VIEWER_REASON_PDF_NO_SLIDES),
            PdfExportError::Render { slide, error } => Message::new(
                keys::VIEWER_REASON_PDF_SLIDE,
                Args::new()
                    .number("number", *slide as f64 + 1.0)
                    .message("reason", reason::render_error(error)),
            ),
            PdfExportError::Pdf(
                PdfError::Invalid { page, .. }
                | PdfError::NoFace { page, .. }
                | PdfError::Image { page, .. }
                | PdfError::Raster { page, .. }
                | PdfError::UnsafeLink { page, .. },
            ) => Message::new(
                keys::VIEWER_REASON_PDF_PAGE,
                Args::new().number("number", *page as f64),
            ),
        }
    }

    /// The message that reports the failure: what could not be done and why.
    #[must_use]
    pub fn message(&self) -> Message {
        Message::new(
            APP_PDF_FAILURE,
            Args::new().message("reason", self.reason()),
        )
    }
}

impl Viewer {
    /// The deck as a PDF document: every slide the deck does not hide, and the hidden ones
    /// too when `hidden`, in deck order.
    ///
    /// # Errors
    ///
    /// [`PdfExportError`] when no deck has built, its faces cannot be read, a slide cannot be
    /// drawn, or the pages cannot be written.
    pub fn export_pdf(&self, hidden: bool) -> Result<PdfOutput, PdfExportError> {
        let source = self.page_source()?;
        let slides = exported_slides(&source.deck, hidden);
        build_pdf(&source, &slides, &mut |_| true)
    }

    /// What draws the pages of a document from the presentation shown.
    ///
    /// # Errors
    ///
    /// [`PdfExportError::NotBuilt`] when no presentation has built, and
    /// [`PdfExportError::Fonts`] when its faces could not be read.
    pub(crate) fn page_source(&self) -> Result<PageSource, PdfExportError> {
        let session = self.app.shown().ok_or(PdfExportError::NotBuilt)?;
        let deck = &session.built().ok_or(PdfExportError::NotBuilt)?.deck;
        let fonts = match session.deck_fonts() {
            Some(Ok(fonts)) => fonts.clone(),
            Some(Err(e)) => return Err(PdfExportError::Fonts(e.to_string())),
            None => return Err(PdfExportError::NotBuilt),
        };
        Ok(PageSource {
            deck: Arc::clone(deck),
            fonts,
            notices: Notices::of(self.app.l10n(), deck.slides.len()),
            unshown: unshown_mark(session.fonts(), self.app.language(), self.app.l10n()),
        })
    }

    /// The export the viewer's 「Export PDF」 made, once; the app saves it where it saves
    /// files and reports where with `App::notify`.
    pub fn take_pdf(&mut self) -> Option<Result<PdfOutput, PdfExportError>> {
        self.slides.pdf.take()
    }
}
