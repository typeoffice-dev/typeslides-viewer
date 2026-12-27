//! What a host reads and does of the animation display (embedding.md 「애니메이션 표시」): the
//! effect rows of a slide, the effect selected, and the play of the slide's timeline. The rows
//! are read from the slide's own `p:timing` per call; nothing is kept.

/// One effect of a slide, as the animation pane of the viewer lists it: those of the slide's own
/// sequence first, then those a click on a shape starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectInfo {
    /// The effect's place in the list, from 0; the pane numbers its rows from 1.
    pub index: usize,
    /// The `p:cNvPr` id of the shape the effect targets, as the file has it.
    pub shape: String,
    /// The key of the shape in the drawing (the value of the state's `selection`), none for a
    /// target the slide does not hold.
    pub key: Option<String>,
    /// How the pane calls the shape: its words, else its name, else a localized phrase naming
    /// its number.
    pub name: String,
    /// The click step: 0 for an effect that starts with the slide, 1 for the first click, and
    /// so on; an effect started with or after another carries the step of the click before it.
    pub step: u32,
    /// The number the effect's order tag shows, which is its click step (0 is the tag of an
    /// effect that starts by itself); none for a tag that shows a bolt, that of an effect a trigger
    /// starts.
    pub tag: Option<u32>,
    /// The `p:cNvPr` id of the shape a click on which starts the effect, whose clicks `step`
    /// then counts, or of the media whose [`bookmark`](Self::bookmark) starts it; none for an
    /// effect of the slide's own sequence.
    pub trigger: Option<String>,
    /// The bookmark of the media `trigger` that starts the effect; none for one a click starts.
    pub bookmark: Option<String>,
    /// How the effect starts: `"click"`, `"with"` or `"after"`.
    pub start: &'static str,
    /// What the effect does: `"entrance"`, `"emphasis"`, `"exit"`, `"path"`, `"media"` or
    /// `"other"`.
    pub class: &'static str,
    /// Whether the viewer plays the effect: false for one it reads and cannot draw, which the
    /// pane dims.
    pub playable: bool,
    /// Whether the shape is selected on the canvas.
    pub selected: bool,
}

/// Why a play of the slide's effects ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectsEnd {
    /// The last click step settled.
    Settled,
    /// Escape.
    Escape,
    /// Another slide was shown.
    Slide,
    /// A build changed the presentation.
    Rebuilt,
    /// A call of the host, or the pane's own button.
    Api,
}

impl EffectsEnd {
    /// The reason's name in an event.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            EffectsEnd::Settled => "settled",
            EffectsEnd::Escape => "escape",
            EffectsEnd::Slide => "slide",
            EffectsEnd::Rebuilt => "rebuilt",
            EffectsEnd::Api => "api",
        }
    }
}

/// Why a call about the animation display was not run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EffectsError {
    /// No presentation is built.
    NoDeck,
    /// The deck has no such slide.
    NoSlide(usize),
    /// The call needs the normal view, which is not the one shown.
    NotNormal,
    /// The slide shown has no effect for the shape.
    NoEffect(String),
    /// The slide has no effect with the index.
    BadIndex(usize),
    /// The slide shown has no animation to play.
    NoEffects,
    /// The slide's timeline could not be read.
    CannotPlay(String),
}

impl EffectsError {
    /// The code a host tests.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            EffectsError::NoDeck => "no-deck",
            EffectsError::NoSlide(_) => "no-slide",
            EffectsError::NotNormal => "not-normal",
            EffectsError::NoEffect(_) => "no-effect",
            EffectsError::BadIndex(_) => "bad-arguments",
            EffectsError::NoEffects => "no-effects",
            EffectsError::CannotPlay(_) => "cannot-play",
        }
    }

    /// An English sentence for a log.
    #[must_use]
    pub fn message(&self) -> String {
        match self {
            EffectsError::NoDeck => "no presentation is built".to_owned(),
            EffectsError::NoSlide(i) => format!("the presentation has no slide {i}"),
            EffectsError::NotNormal => "the animation display is of the normal view".to_owned(),
            EffectsError::NoEffect(shape) => {
                format!("the slide shown has no effect for the shape {shape}")
            }
            EffectsError::BadIndex(i) => format!("the slide has no effect {i}"),
            EffectsError::NoEffects => "the slide shown has no animation".to_owned(),
            EffectsError::CannotPlay(why) => format!("the timeline cannot be read: {why}"),
        }
    }
}
