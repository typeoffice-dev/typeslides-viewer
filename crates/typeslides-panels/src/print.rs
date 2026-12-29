//! 「인쇄」: the dialog that asks what the pages of a print show (viewer.md 「인쇄」), as both apps
//! place it, and the print it asks for. The system's own print window follows it with the printer,
//! the copies and the sheets; this one holds what only the presentation knows.
//!
//! A print reads the deck as it stood when 「인쇄」 was pressed; nothing here runs on an edit.

use std::collections::BTreeSet;
use std::sync::{Arc, Weak};

use egui::{Grid, Ui, Widget, vec2};
use typecore_apphost::paper::PaperSize;
use typecore_l10n::{Args, Key, Localizer, ScreenText};
use typecore_look::Look;
use typecore_look::tokens::dialog::{COLUMN_GAP, HINT_TEXT, LABEL_WIDTH, ROW_GAP};
use typecore_look::widgets::{
    Checkbox, DialogButton, DialogKind, DialogSpec, Dropdown, Label, TextField, Tone,
};
use typeslides_model::deck::Deck;
use typeslides_playback::named_custom_shows;
use typeslides_render::print::{Paper, PrintSetup, PrintShape};
use typeslides_render::{ColourMode, HandoutSlides, slide_number, slide_size};

use crate::keys::{
    VIEWER_PRINT_CANCEL, VIEWER_PRINT_COLOUR, VIEWER_PRINT_COLOUR_BLACK,
    VIEWER_PRINT_COLOUR_COLOUR, VIEWER_PRINT_COLOUR_GREY, VIEWER_PRINT_DIALOG, VIEWER_PRINT_FIT,
    VIEWER_PRINT_FRAME, VIEWER_PRINT_HIDDEN, VIEWER_PRINT_NOTE, VIEWER_PRINT_NUMBERS,
    VIEWER_PRINT_NUMBERS__HINT, VIEWER_PRINT_NUMBERS_NONE, VIEWER_PRINT_PAPER,
    VIEWER_PRINT_PAPER_A3, VIEWER_PRINT_PAPER_A4, VIEWER_PRINT_PAPER_A5, VIEWER_PRINT_PAPER_B5,
    VIEWER_PRINT_PAPER_JIS_B5, VIEWER_PRINT_PAPER_LEGAL, VIEWER_PRINT_PAPER_LETTER,
    VIEWER_PRINT_PAPER_TABLOID, VIEWER_PRINT_RUN, VIEWER_PRINT_SHAPE, VIEWER_PRINT_SHAPE_HANDOUTS,
    VIEWER_PRINT_SHAPE_NOTES, VIEWER_PRINT_SHAPE_OUTLINE, VIEWER_PRINT_SHAPE_SLIDES,
    VIEWER_PRINT_SLIDE_NUMBERS, VIEWER_PRINT_SLIDES, VIEWER_PRINT_SLIDES_ALL,
    VIEWER_PRINT_SLIDES_CURRENT, VIEWER_PRINT_SLIDES_CUSTOM, VIEWER_PRINT_SLIDES_NUMBERS,
    VIEWER_PRINT_TURN, VIEWER_PRINT_TURN_UPRIGHT, VIEWER_PRINT_TURN_WIDE,
};
use crate::list::shown_in_show;

/// Which slides a print takes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum PrintSlides {
    /// 「모든 슬라이드」.
    #[default]
    All,
    /// 「현재 슬라이드」.
    Current,
    /// 「범위 지정」: the numbers typed in [`PrintForm::numbers`].
    Numbers,
    /// The custom show at this place in the deck's list.
    Custom(usize),
}

/// What 「인쇄」 asks for.
#[derive(Clone, Debug, PartialEq)]
pub struct PrintForm {
    pub shape: PrintShape,
    pub slides: PrintSlides,
    /// The slides typed for [`PrintSlides::Numbers`], as `1, 3, 5-12`.
    pub numbers: String,
    pub paper: PaperSize,
    /// Whether the pages lie wide.
    pub wide: bool,
    pub colour: ColourMode,
    pub fit: bool,
    pub frame: bool,
    /// Whether a handout prints each slide's number under it (「유인물에 슬라이드 번호 인쇄」).
    pub slide_numbers: bool,
    /// Whether the slides the deck hides are printed with the others.
    pub hidden: bool,
    shows: Shows,
}

/// The custom shows of a build's deck, each its name and its slides, read once a build and shared
/// by the copies of the form that hold them.
#[derive(Clone, Debug, Default)]
struct Shows {
    read_of: Weak<Deck>,
    named: Arc<Vec<(String, Vec<usize>)>>,
}

impl PartialEq for Shows {
    fn eq(&self, other: &Self) -> bool {
        self.named == other.named
    }
}

impl Shows {
    /// The shows of `deck`, read again when it is another build than the one read last.
    fn follow(&mut self, deck: &Arc<Deck>) {
        let built = Arc::downgrade(deck);
        if !Weak::ptr_eq(&self.read_of, &built) {
            self.named = Arc::new(named_custom_shows(deck));
            self.read_of = built;
        }
    }
}

impl PrintForm {
    /// The form of `deck` on `paper` as the dialog opens.
    #[must_use]
    pub fn new(deck: &Arc<Deck>, paper: PaperSize) -> Self {
        let mut form = PrintForm {
            shape: PrintShape::Slides,
            slides: PrintSlides::All,
            numbers: String::new(),
            paper,
            wide: false,
            colour: ColourMode::Colour,
            fit: true,
            frame: false,
            slide_numbers: false,
            hidden: false,
            shows: Shows::default(),
        };
        form.follow(deck);
        form.show_as(deck, PrintShape::Slides);
        form
    }

    /// The form as it was answered before, for `deck` as it stands now: a custom show it no longer
    /// has gives way to every slide.
    #[must_use]
    pub fn of(mut self, deck: &Arc<Deck>) -> Self {
        self.follow(deck);
        if matches!(self.slides, PrintSlides::Custom(at) if at >= self.shows.named.len()) {
            self.slides = PrintSlides::All;
        }
        self
    }

    /// Reads the custom shows the form offers from `deck` when it is another build than the one
    /// they were read from; the dialog calls it before it draws.
    pub fn follow(&mut self, deck: &Arc<Deck>) {
        self.shows.follow(deck);
    }

    /// Prints `shape`, with what goes with it: a slide alone turns the pages as it lies, anything
    /// else stands upright, and the slides of a handout have a frame and their number.
    pub fn show_as(&mut self, deck: &Deck, shape: PrintShape) {
        self.shape = shape;
        let (width, height) = slide_size(deck);
        self.wide = shape == PrintShape::Slides && width > height;
        self.frame = several(shape);
        self.slide_numbers = several(shape);
    }

    /// The slides the form prints, by their index in the deck, `current` being the one shown;
    /// `None` when what is typed names no slides.
    #[must_use]
    pub fn chosen(&self, deck: &Deck, current: usize) -> Option<Vec<usize>> {
        let count = deck.slides.len();
        let printed = |i: &usize| *i < count && (self.hidden || shown_in_show(deck, *i));
        match &self.slides {
            PrintSlides::All => Some((0..count).filter(printed).collect()),
            // A slide named alone is printed though the deck hides it.
            PrintSlides::Current => {
                Some((current < count).then_some(current).into_iter().collect())
            }
            PrintSlides::Numbers => numbered(&self.numbers, slide_number(deck, 0), count),
            PrintSlides::Custom(at) => self
                .shows
                .named
                .get(*at)
                .map(|(_, slides)| slides.iter().copied().filter(printed).collect()),
        }
    }

    /// How the pages are laid out.
    #[must_use]
    pub fn setup(&self) -> PrintSetup {
        let (short, long) = self.paper.points();
        PrintSetup {
            shape: self.shape,
            paper: match self.wide {
                true => Paper::points(long, short),
                false => Paper::points(short, long),
            },
            fit: self.fit,
            frame: self.frame,
            numbers: self.slide_numbers,
        }
    }
}

/// Whether `shape` prints several slides on a page.
fn several(shape: PrintShape) -> bool {
    matches!(shape, PrintShape::Handouts(slides) if slides.a_page().is_some())
}

/// The slides `text` names, by their index among `count` whose first bears the number `first`:
/// numbers and ranges (`5-12`) with commas or spaces between them, each slide once at the first
/// place that names it; `None` when a part is no number, names no slide, or nothing is named.
#[must_use]
pub fn numbered(text: &str, first: u32, count: usize) -> Option<Vec<usize>> {
    let index = |number: &str| {
        let number = number.trim().parse::<u32>().ok()?;
        let at = usize::try_from(number.checked_sub(first)?).ok()?;
        (at < count).then_some(at)
    };
    let mut slides: Vec<usize> = Vec::new();
    let mut named = BTreeSet::new();
    // The spaces of 「5 - 12」 separate nothing.
    let text = text.replace(" -", "-").replace("- ", "-");
    for part in text.split([',', ' ']).filter(|p| !p.is_empty()) {
        let (from, to) = match part.split_once('-') {
            Some((from, to)) => (index(from)?, index(to)?),
            None => (index(part)?, index(part)?),
        };
        if to < from {
            return None;
        }
        slides.extend((from..=to).filter(|slide| named.insert(*slide)));
    }
    (!slides.is_empty()).then_some(slides)
}

/// What a print may show, in the order the list names it.
const SHAPES: [PrintShape; 8] = [
    PrintShape::Slides,
    PrintShape::Handouts(HandoutSlides::Two),
    PrintShape::Handouts(HandoutSlides::Three),
    PrintShape::Handouts(HandoutSlides::Four),
    PrintShape::Handouts(HandoutSlides::Six),
    PrintShape::Handouts(HandoutSlides::Nine),
    PrintShape::Notes,
    PrintShape::Handouts(HandoutSlides::Outline),
];

/// The colours a print may have, in the order the list names them.
const COLOURS: [(ColourMode, Key); 3] = [
    (ColourMode::Colour, VIEWER_PRINT_COLOUR_COLOUR),
    (ColourMode::Grayscale, VIEWER_PRINT_COLOUR_GREY),
    (ColourMode::BlackAndWhite, VIEWER_PRINT_COLOUR_BLACK),
];

/// The name of `shape` in the list.
fn shape_name(l10n: &Localizer, shape: PrintShape) -> ScreenText {
    match shape {
        PrintShape::Slides => l10n.text(VIEWER_PRINT_SHAPE_SLIDES),
        PrintShape::Notes => l10n.text(VIEWER_PRINT_SHAPE_NOTES),
        PrintShape::Handouts(slides) => match slides.a_page() {
            Some(count) => l10n.text_with(
                VIEWER_PRINT_SHAPE_HANDOUTS,
                &Args::new().number("count", count as f64),
            ),
            None => l10n.text(VIEWER_PRINT_SHAPE_OUTLINE),
        },
    }
}

/// The name of `paper` in the list.
fn paper_name(paper: PaperSize) -> Key {
    match paper {
        PaperSize::A3 => VIEWER_PRINT_PAPER_A3,
        PaperSize::A4 => VIEWER_PRINT_PAPER_A4,
        PaperSize::A5 => VIEWER_PRINT_PAPER_A5,
        PaperSize::B5 => VIEWER_PRINT_PAPER_B5,
        PaperSize::JisB5 => VIEWER_PRINT_PAPER_JIS_B5,
        PaperSize::Letter => VIEWER_PRINT_PAPER_LETTER,
        PaperSize::Legal => VIEWER_PRINT_PAPER_LEGAL,
        PaperSize::Tabloid => VIEWER_PRINT_PAPER_TABLOID,
    }
}

/// The title, width and buttons of 「인쇄」; 「인쇄」 is button 1, pressed when `ready`.
#[must_use]
pub fn print_spec(l10n: &Localizer, ready: bool) -> DialogSpec {
    DialogSpec {
        title: l10n.text(VIEWER_PRINT_DIALOG),
        kind: DialogKind::Export,
        buttons: vec![
            DialogButton::secondary(l10n.text(VIEWER_PRINT_CANCEL)),
            DialogButton {
                enabled: ready,
                ..DialogButton::primary(l10n.text(VIEWER_PRINT_RUN))
            },
        ],
    }
}

/// Draws what 「인쇄」 asks of `deck`, whose slide `current` is shown, and changes `form` as it is
/// answered.
pub fn print_body(
    ui: &mut Ui,
    look: &Look,
    l10n: &Localizer,
    (deck, current): (&Deck, usize),
    form: &mut PrintForm,
) {
    Grid::new("typeslides-panels-print-fields")
        .num_columns(2)
        .min_col_width(LABEL_WIDTH)
        .spacing(vec2(COLUMN_GAP, ROW_GAP))
        .show(ui, |ui| {
            let shapes = SHAPES.map(|s| (s, shape_name(l10n, s))).to_vec();
            let at = SHAPES.iter().position(|s| *s == form.shape).unwrap_or(0);
            if let Some(shape) = row(ui, look, l10n, VIEWER_PRINT_SHAPE, shapes, at) {
                form.show_as(deck, shape);
            }

            let slides = slides_of(l10n, &form.shows.named);
            let at = slides.iter().position(|(s, _)| *s == form.slides);
            if let Some(chosen) = row(ui, look, l10n, VIEWER_PRINT_SLIDES, slides, at.unwrap_or(0))
            {
                form.slides = chosen;
            }
            if form.slides == PrintSlides::Numbers {
                ui.add(Label::new(l10n.text(VIEWER_PRINT_NUMBERS)));
                let width = ui.available_width();
                TextField::new(
                    look,
                    &mut form.numbers,
                    l10n.text(VIEWER_PRINT_NUMBERS),
                    width,
                )
                .dialog()
                .hint(l10n.text(VIEWER_PRINT_NUMBERS__HINT))
                .ui(ui);
                ui.end_row();
            }

            let papers = PaperSize::ALL
                .map(|p| (p, l10n.text(paper_name(p))))
                .to_vec();
            let at = PaperSize::ALL.iter().position(|p| *p == form.paper);
            if let Some(paper) = row(ui, look, l10n, VIEWER_PRINT_PAPER, papers, at.unwrap_or(0)) {
                form.paper = paper;
            }

            let turns = vec![
                (false, l10n.text(VIEWER_PRINT_TURN_UPRIGHT)),
                (true, l10n.text(VIEWER_PRINT_TURN_WIDE)),
            ];
            let at = usize::from(form.wide);
            if let Some(wide) = row(ui, look, l10n, VIEWER_PRINT_TURN, turns, at) {
                form.wide = wide;
            }

            let colours = COLOURS.map(|(c, name)| (c, l10n.text(name))).to_vec();
            let at = COLOURS.iter().position(|(c, _)| *c == form.colour);
            if let Some(colour) = row(
                ui,
                look,
                l10n,
                VIEWER_PRINT_COLOUR,
                colours,
                at.unwrap_or(0),
            ) {
                form.colour = colour;
            }
        });

    Checkbox::new(look, &mut form.fit, l10n.text(VIEWER_PRINT_FIT)).ui(ui);
    Checkbox::new(look, &mut form.frame, l10n.text(VIEWER_PRINT_FRAME))
        .enabled(form.shape == PrintShape::Slides || several(form.shape))
        .ui(ui);
    Checkbox::new(
        look,
        &mut form.slide_numbers,
        l10n.text(VIEWER_PRINT_SLIDE_NUMBERS),
    )
    .enabled(several(form.shape))
    .ui(ui);
    let hidden = (0..deck.slides.len())
        .filter(|i| !shown_in_show(deck, *i))
        .count();
    Checkbox::new(
        look,
        &mut form.hidden,
        l10n.text_with(
            VIEWER_PRINT_HIDDEN,
            &Args::new().number("count", hidden as f64),
        ),
    )
    .enabled(hidden > 0 && matches!(form.slides, PrintSlides::All | PrintSlides::Custom(_)))
    .ui(ui);

    let note = match form.chosen(deck, current) {
        Some(slides) => l10n.text_with(
            VIEWER_PRINT_NOTE,
            &Args::new().number("count", slides.len() as f64),
        ),
        None => l10n.text(VIEWER_PRINT_NUMBERS_NONE),
    };
    ui.add(
        Label::new(note)
            .tone(Tone::Secondary)
            .size(HINT_TEXT)
            .wrap(),
    );
}

/// What the list of slides offers: all of them, the one shown, a range, and each of the custom
/// shows `shows`.
fn slides_of(l10n: &Localizer, shows: &[(String, Vec<usize>)]) -> Vec<(PrintSlides, ScreenText)> {
    let mut slides = vec![
        (PrintSlides::All, l10n.text(VIEWER_PRINT_SLIDES_ALL)),
        (PrintSlides::Current, l10n.text(VIEWER_PRINT_SLIDES_CURRENT)),
        (PrintSlides::Numbers, l10n.text(VIEWER_PRINT_SLIDES_NUMBERS)),
    ];
    slides.extend(shows.iter().enumerate().map(|(at, (name, _))| {
        let name = l10n.text_with(
            VIEWER_PRINT_SLIDES_CUSTOM,
            &Args::new().text("name", name.as_str()),
        );
        (PrintSlides::Custom(at), name)
    }));
    slides
}

/// A row of the dialog: the label `name` and the list of `options`; the one pressed.
fn row<T: Clone>(
    ui: &mut Ui,
    look: &Look,
    l10n: &Localizer,
    name: Key,
    options: Vec<(T, ScreenText)>,
    chosen: usize,
) -> Option<T> {
    ui.add(Label::new(l10n.text(name)));
    let width = ui.available_width();
    let pressed = Dropdown::new(look, l10n.text(name), options, chosen, width).show(ui);
    ui.end_row();
    pressed
}

#[cfg(test)]
mod tests {
    use typecore_l10n::Language;

    use super::*;
    use crate::RESOURCES;
    use crate::test_decks::{deck, least};

    /// Five slides, the third hidden, and a custom show of the fifth and the third.
    fn five() -> Arc<Deck> {
        let deck = deck(
            r#"    <Slide layout="l" key="s1" />
    <Slide layout="l" key="s2" />
    <Slide layout="l" key="s3" show={false} />
    <Slide layout="l" key="s4" />
    <Slide layout="l" key="s5" />
    <CustomShow name="Short" slides={["s5", "s3"]} />"#,
        );
        Arc::new(deck)
    }

    /// [`five`] with `count` custom shows, each named by its place, of the slides of its one.
    fn with_shows(count: usize) -> Arc<Deck> {
        let mut deck = Arc::unwrap_or_clone(five());
        let shows = deck.presentation.cust_show_lst.as_deref_mut();
        let shows = &mut shows.expect("a list of custom shows").cust_show;
        let one = shows[0].clone();
        *shows = (0..count)
            .map(|i| {
                let mut show = one.clone();
                show.name = Some(format!("Show {i}"));
                show.id = i64::try_from(i).ok();
                show
            })
            .collect();
        Arc::new(deck)
    }

    #[test]
    fn numbers_and_ranges_name_slides_in_the_order_typed() {
        let named = |text| numbered(text, 1, 12);
        assert_eq!(named("1, 3, 5-7"), Some(vec![0, 2, 4, 5, 6]));
        assert_eq!(named("9 2"), Some(vec![8, 1]));
        assert_eq!(named("5 - 6"), Some(vec![4, 5]));
        assert_eq!(named("2, 1-3"), Some(vec![1, 0, 2]), "each slide once");
        assert_eq!(
            numbered("0-1", 0, 3),
            Some(vec![0, 1]),
            "the deck counts from 0"
        );
        for wrong in ["", " , ", "0", "13", "7-5", "3-", "-3", "one", "1;2"] {
            assert_eq!(named(wrong), None, "{wrong:?}");
        }
    }

    #[test]
    fn a_hidden_slide_is_printed_when_it_is_asked_for() {
        let deck = five();
        let mut form = PrintForm::new(&deck, PaperSize::A4);
        assert_eq!(form.chosen(&deck, 2), Some(vec![0, 1, 3, 4]));
        form.slides = PrintSlides::Custom(0);
        assert_eq!(form.chosen(&deck, 2), Some(vec![4]));
        form.hidden = true;
        assert_eq!(form.chosen(&deck, 2), Some(vec![4, 2]));
        form.slides = PrintSlides::All;
        assert_eq!(form.chosen(&deck, 2), Some(vec![0, 1, 2, 3, 4]));
        form.hidden = false;
        form.slides = PrintSlides::Current;
        assert_eq!(form.chosen(&deck, 2), Some(vec![2]));
        form.slides = PrintSlides::Numbers;
        assert_eq!(form.chosen(&deck, 2), None, "nothing is typed");
        form.numbers = "3".to_owned();
        assert_eq!(form.chosen(&deck, 2), Some(vec![2]));
    }

    /// The first values of each shape, as PowerPoint's print window opens with them.
    #[test]
    fn a_shape_brings_its_turn_its_frames_and_its_numbers() {
        let deck = five();
        let mut form = PrintForm::new(&deck, PaperSize::A4);
        let values = |form: &PrintForm| (form.wide, form.frame, form.slide_numbers);
        assert_eq!(values(&form), (true, false, false));
        assert!(form.fit);
        form.show_as(&deck, PrintShape::Handouts(HandoutSlides::Six));
        assert_eq!(values(&form), (false, true, true));
        for shape in [
            PrintShape::Notes,
            PrintShape::Handouts(HandoutSlides::Outline),
        ] {
            form.show_as(&deck, shape);
            assert_eq!(values(&form), (false, false, false), "{shape:?}");
        }
        form.show_as(&deck, PrintShape::Slides);
        assert_eq!(values(&form), (true, false, false));
        let (short, long) = PaperSize::A4.points();
        assert_eq!(form.setup().paper, Paper::points(long, short));
    }

    #[test]
    fn a_custom_show_the_deck_no_longer_has_gives_way_to_every_slide() {
        let mut form = PrintForm::new(&five(), PaperSize::Letter);
        form.slides = PrintSlides::Custom(0);
        assert_eq!(form.clone().of(&five()).slides, PrintSlides::Custom(0));
        let without = Arc::new(deck(r#"    <Slide layout="l" key="s1" />"#));
        assert_eq!(form.of(&without).slides, PrintSlides::All);
    }

    /// The shows offered are the deck's, read again when a build changes them under the dialog.
    #[test]
    fn the_custom_shows_offered_are_those_of_the_build_shown() {
        let l10n = Localizer::new(Language::Korean, &[&RESOURCES]);
        let offered = |form: &PrintForm| slides_of(&l10n, &form.shows.named).len() - 3;
        let mut form = PrintForm::new(&with_shows(2), PaperSize::A4);
        for count in [2, 3, 0, 1, 2, 1] {
            let deck = with_shows(count);
            form.follow(&deck);
            assert_eq!(*form.shows.named, named_custom_shows(&deck));
            assert_eq!(offered(&form), count);
            form.slides = PrintSlides::Custom(1);
            let printed = (count > 1).then(|| vec![4]);
            assert_eq!(form.chosen(&deck, 0), printed, "{count} shows");
        }
    }

    /// The times of what a frame of the open dialog asks of the deck's custom shows, for 1, 4 and
    /// 16 times as many of them: a frame reads none of them again.
    #[test]
    fn a_frame_of_the_dialog_costs_the_same_for_any_number_of_custom_shows() {
        let times = [250, 1_000, 4_000].map(|count| {
            let deck = with_shows(count);
            let mut form = PrintForm::new(&deck, PaperSize::A4);
            form.slides = PrintSlides::Custom(count - 1);
            least(9, || {
                for _ in 0..20 {
                    form.follow(&deck);
                    assert_eq!(form.chosen(&deck, 0), Some(vec![4]));
                }
            })
        });
        let grown = times[2].as_secs_f64() / times[0].as_secs_f64();
        assert!(grown < 8.0, "{grown:.1} times, {times:?}");
    }
}
