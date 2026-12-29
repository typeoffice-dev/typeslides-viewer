//! The form of 「PDF로 내보내기」, drawn once for the two dialogs that ask it: the desktop's, which
//! saves into a folder, and the web page's, whose file the browser saves (viewer.md 「PDF로
//! 내보내기」; mockup 「뷰어 · PDF로 내보내기」, 「뷰어 태블릿 · PDF로 내보내기」, 「뷰어 휴대폰 · PDF로
//! 내보내기」).

use egui::{Grid, Ui, Widget, vec2};
use typecore_app::variants::combination_name;
use typecore_l10n::{Args, Localizer, ScreenText};
use typecore_look::Look;
use typecore_look::icons::Icon;
use typecore_look::tokens::dialog::{COLUMN_GAP, HINT_TEXT, LABEL_WIDTH, ROW_GAP};
use typecore_look::widgets::{
    Button, Checkbox, DialogButton, DialogKind, DialogSpec, Label, TextField, Tone, WarningLine,
    describe,
};

use crate::keys::{
    VIEWER_PDF_CANCEL, VIEWER_PDF_DIALOG, VIEWER_PDF_FILE_NAME, VIEWER_PDF_HIDDEN, VIEWER_PDF_HINT,
    VIEWER_PDF_LOCATION, VIEWER_PDF_RUN, VIEWER_PDF_VARIANT,
};
use crate::{SLIDES_TEXTS, Viewer};

/// What the form edits.
pub(crate) struct ExportFields<'a> {
    /// The file's name.
    pub(crate) name: &'a mut String,
    /// What the folder's button says; nothing where the browser saves the file, and the form then
    /// has no 「위치」.
    pub(crate) place: Option<ScreenText>,
    /// Whether the hidden slides go out too.
    pub(crate) hidden: &'a mut bool,
}

/// What the form says of the presentation it exports.
pub(crate) struct Exported {
    /// How many slides the presentation hides and how many it shows.
    counts: (usize, usize),
    /// The names of the variant viewed, which is the one exported.
    variant: Option<String>,
    /// A line for each font installed on this computer that laid slides out.
    installed: Vec<ScreenText>,
}

impl Exported {
    /// How many slides go out, the hidden ones with them when `hidden`.
    pub(crate) fn pages(&self, hidden: bool) -> usize {
        let (kept_back, shown) = self.counts;
        if hidden { shown + kept_back } else { shown }
    }
}

impl Viewer {
    /// What the form says of the presentation shown.
    pub(crate) fn exported(&self) -> Exported {
        let l10n = self.app.l10n();
        Exported {
            counts: self.slide_counts(),
            variant: self
                .app
                .shown()
                .and_then(|s| combination_name(l10n, s.variants(), s.variant())),
            installed: self.app.font_report().export_warnings(l10n, &SLIDES_TEXTS),
        }
    }
}

/// The dialog's title, width and buttons; 「내보내기」 waits until the form is `ready`.
pub(crate) fn export_spec(l10n: &Localizer, ready: bool) -> DialogSpec {
    DialogSpec {
        title: l10n.text(VIEWER_PDF_DIALOG),
        kind: DialogKind::Export,
        buttons: vec![
            DialogButton::secondary(l10n.text(VIEWER_PDF_CANCEL)),
            DialogButton {
                enabled: ready,
                ..DialogButton::primary(l10n.text(VIEWER_PDF_RUN))
            },
        ],
    }
}

/// Draws the form: the file name, the folder it is saved in, the hidden slides and what goes out;
/// whether the folder was pressed, which asks for another in the system's window.
pub(crate) fn export_form(
    ui: &mut Ui,
    look: &Look,
    l10n: &Localizer,
    fields: ExportFields<'_>,
    exported: &Exported,
) -> bool {
    let ExportFields {
        name,
        place,
        hidden,
    } = fields;
    let pages = exported.pages(*hidden);
    let mut choose = false;
    Grid::new("typeslides-viewer-export-fields")
        .num_columns(2)
        .min_col_width(LABEL_WIDTH)
        .spacing(vec2(COLUMN_GAP, ROW_GAP))
        .show(ui, |ui| {
            ui.add(Label::new(l10n.text(VIEWER_PDF_FILE_NAME)));
            let width = ui.available_width();
            TextField::new(look, name, l10n.text(VIEWER_PDF_FILE_NAME), width)
                .dialog()
                .ui(ui);
            ui.end_row();
            if let Some(place) = place {
                ui.add(Label::new(l10n.text(VIEWER_PDF_LOCATION)));
                choose = Button::secondary(look, place)
                    .icon(Icon::Folder)
                    .as_field(l10n.text(VIEWER_PDF_LOCATION), width)
                    .ui(ui)
                    .clicked();
                ui.end_row();
            }
        });
    let (kept_back, _) = exported.counts;
    let check = Checkbox::new(
        look,
        hidden,
        l10n.text_with(
            VIEWER_PDF_HIDDEN,
            &Args::new().number("count", kept_back as f64),
        ),
    )
    .ui(ui);
    let taken = l10n.text_with(VIEWER_PDF_HINT, &Args::new().number("count", pages as f64));
    describe(&check, &taken);
    ui.add(hint(taken));
    // A variant viewed is the one exported (viewer.md 「PDF로 내보내기」).
    if let Some(variant) = &exported.variant {
        ui.add(hint(l10n.text_with(
            VIEWER_PDF_VARIANT,
            &Args::new().text("names", variant),
        )));
    }
    // Slides laid out with a font installed on this computer are said, and still exported.
    for line in &exported.installed {
        ui.add(WarningLine::new(look, line.clone()));
    }
    choose
}

/// A sentence that explains what the dialog asks.
pub(crate) fn hint(text: ScreenText) -> Label {
    Label::new(text)
        .tone(Tone::Secondary)
        .size(HINT_TEXT)
        .wrap()
}
