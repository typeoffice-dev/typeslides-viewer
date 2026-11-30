//! The status bar (viewer.md 「창 구성」 상태 표시줄, 「공용 패널」 패널과 답): the shared cells
//! the panels draw (the page position, the UI language, the errors of files that never built, the
//! zoom control) and the cells the app draws itself (its commands and indicators), in the order
//! and with the presence the app gives. The look's `StatusSegment` draws each cell, shortens the
//! left group's text with an ellipsis and gives the whole text as the tooltip.
//!
//! What one edit does through the bar: the build that carries it changes the page count or the
//! errors only when the edit did, and the next frame reads them ([`StatusValues`]); nothing is
//! kept between frames.
//!
//! Bound: nothing is kept; the cells live for one frame.

use egui::Ui;
use typecore_canvas::{ZOOM_STEPS, Zoom};
use typecore_l10n::{Args, Localizer, ScreenText};
use typecore_look::form::WidthClass;
use typecore_look::widgets::{StatusSegment, WindowLayout, ZoomAnswer, ZoomNames, ZoomSlider};

use crate::PanelEnv;
use crate::keys::{
    VIEWER_STATUS_ERRORS, VIEWER_STATUS_LANGUAGE, VIEWER_ZOOM_PERCENT, VIEWER_ZOOM_SLIDER,
};

/// One cell of the status bar.
pub enum StatusCell<'c, R> {
    /// The page shown and the document's page count, while a document is built.
    Position,
    /// The UI language's own name.
    Language,
    /// 「오류 n」 while the files have never built.
    Errors,
    /// The zoom control of the normal view.
    Zoom(ZoomCell),
    /// A cell the app draws itself (a command's button, an indicator), and what it answers.
    App(AppCell<'c, R>),
}

/// A status bar cell the app draws: it draws in the bar's `Ui` and answers what was pressed.
pub type AppCell<'c, R> = Box<dyn FnOnce(&mut Ui) -> Option<R> + 'c>;

/// What the zoom control shows.
pub struct ZoomCell {
    /// The scale the page is shown at, which the control's steps start from.
    pub shown: f32,
    /// The scale the percentage names; `None` before a fitted page was first drawn.
    pub percent: Option<f32>,
    /// The names of its 「−」, 「+」 and fit buttons: the app's commands' names.
    pub zoom_out: ScreenText,
    pub zoom_in: ScreenText,
    pub fit: ScreenText,
}

/// A step of the zoom control.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ZoomStep {
    /// The fit button: 「창에 맞춤」.
    Fit,
    /// 「+」, the step larger than the scale shown: 「확대」.
    In,
    /// 「−」, the step smaller than the scale shown: 「축소」.
    Out,
    /// Any other step of the slider.
    Scale(f32),
}

/// What the status bar answers.
#[derive(Debug)]
pub enum StatusAnswer<R> {
    /// What an app cell answered.
    App(R),
    /// A step of the zoom control.
    Zoom(ZoomStep),
}

/// What the shared cells show this frame, read by the product from its build and view state.
#[derive(Clone, Debug, Default)]
pub struct StatusValues {
    /// The position cell's text in the product's words; `None` while nothing is built.
    pub position: Option<ScreenText>,
    /// How many errors the page area lists while the files have never built; `None` once they
    /// have.
    pub errors: Option<usize>,
    /// Whether the page is shown fitted to the window.
    pub fitted: bool,
}

/// The status bar at the bottom of `layout`: the cells of `left` at its left end and those of
/// `right` at its right end, both left to right; what the cells answered, in their order.
pub fn status_bar<R>(
    layout: &mut WindowLayout<'_>,
    values: &StatusValues,
    env: &PanelEnv<'_>,
    left: Vec<StatusCell<'_, R>>,
    right: Vec<StatusCell<'_, R>>,
) -> Vec<StatusAnswer<R>> {
    let (mut answers, right_answers) = layout.status_bar(
        |ui| cells(ui, values, env, left),
        |ui| cells(ui, values, env, right),
    );
    answers.extend(right_answers);
    answers
}

/// Draws `cells` in `ui`, left to right; what they answered.
fn cells<R>(
    ui: &mut Ui,
    values: &StatusValues,
    env: &PanelEnv<'_>,
    cells: Vec<StatusCell<'_, R>>,
) -> Vec<StatusAnswer<R>> {
    let mut answers = Vec::new();
    for cell in cells {
        match cell {
            StatusCell::Position => {
                if let Some(position) = &values.position {
                    ui.add(StatusSegment::new(env.look, position.clone()));
                }
            }
            StatusCell::Language => {
                ui.add(StatusSegment::new(env.look, language_name(env.l10n)));
            }
            StatusCell::Errors => {
                if let Some(count) = values.errors {
                    let errors = env.l10n.text_with(
                        VIEWER_STATUS_ERRORS,
                        &Args::new().number("count", count as f64),
                    );
                    ui.add(StatusSegment::new(env.look, errors));
                }
            }
            StatusCell::Zoom(cell) => {
                if let Some(step) = zoom_control(ui, values.fitted, env, cell) {
                    answers.push(StatusAnswer::Zoom(step));
                }
            }
            StatusCell::App(draw) => {
                if let Some(answer) = draw(ui) {
                    answers.push(StatusAnswer::App(answer));
                }
            }
        }
    }
    answers
}

/// The UI language of `l10n` named in itself, as the status bar names it.
#[must_use]
pub fn language_name(l10n: &Localizer) -> ScreenText {
    l10n.text_with(
        VIEWER_STATUS_LANGUAGE,
        &Args::new().text("name", l10n.language().native_name()),
    )
}

/// The zoom control: its 「−」 and 「+」 answer the step next to the scale shown, its fit button
/// the fit, its slider any other step.
fn zoom_control(ui: &mut Ui, fitted: bool, env: &PanelEnv<'_>, cell: ZoomCell) -> Option<ZoomStep> {
    let shown = cell.shown;
    let percent = cell.percent.map(|scale| {
        env.l10n.text_with(
            VIEWER_ZOOM_PERCENT,
            &Args::new().number("percent", (f64::from(scale) * 100.0).round()),
        )
    });
    let names = ZoomNames {
        zoom_out: cell.zoom_out,
        zoom_in: cell.zoom_in,
        slider: env.l10n.text(VIEWER_ZOOM_SLIDER),
        fit: cell.fit,
    };
    let form = env.form;
    let mut slider = ZoomSlider::new(env.look, &ZOOM_STEPS, shown, percent, names).fitted(fitted);
    // A touch screen narrower than the wide class changes the scale with two fingers.
    if form.touch() && form.width != WidthClass::Wide {
        slider = slider.compact();
    }
    let answer = slider.show(ui)?;
    let step = |larger| match Zoom::step(shown, larger) {
        Zoom::Scale(scale) => Some(scale),
        Zoom::Fit => None,
    };
    Some(match answer {
        ZoomAnswer::Fit => ZoomStep::Fit,
        ZoomAnswer::Scale(scale) if Some(scale) == step(true) => ZoomStep::In,
        ZoomAnswer::Scale(scale) if Some(scale) == step(false) => ZoomStep::Out,
        ZoomAnswer::Scale(scale) => ZoomStep::Scale(scale),
    })
}
