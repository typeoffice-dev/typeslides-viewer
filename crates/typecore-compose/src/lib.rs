//! An input method's composition, read from egui's input-method events the same way wherever
//! words are typed: in a text body on the canvas (`slideglance-canvas`'s `Words`) and in every
//! text field of the apps (`slideglance-look`'s `TextField`). It depends on neither: the canvas
//! draws a deck, and the look takes plain values only. The composing text is no value until the input
//! method commits it or something else ends it ([`Trigger::ending`], the one table that decides
//! whether such an ending keeps or drops it); a commit hands back the texts the composition
//! showed on its way ([`Steps`]), and the input method's own commit of a text the composer
//! already wrote is dropped once.

use std::ops::Range;

use egui::{Event, Key};
use slideglance_font::is_hangul_codepoint;

/// What an input method is composing: the text it asks to show in place of the selection, and
/// the clause being converted (character offsets into `text`). The words themselves are not
/// changed: the composition is an overlay until it is committed.
#[derive(Clone, Debug, PartialEq)]
pub struct Composition {
    pub text: String,
    pub active: Option<Range<usize>>,
}

/// How an input method composed the text of a commit, for the step or steps the owner of the
/// words records of it. A Hangul composition is taken back one text at a time, as PowerPoint
/// does (after 한글 and a space, undo gives 한글, 한그, 한ㄱ, 한, 하); the composition of another
/// script is one step (viewer.md 「입력기 조합」 「실행 취소 단위」).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Steps {
    /// The texts the composition showed before the committed one, oldest first, each a step
    /// of its own: those of a Hangul composition. Empty for a composition that is one step.
    pub texts: Vec<String>,
    /// The first text was made by the key that committed the composition before this one and
    /// started this one (한 and ㄱ: 한 is committed, ㄱ composes). Undo of the first step
    /// selects the syllable committed with it, or, after a split, takes both back as one step.
    pub joins: bool,
    /// The committed text is what such a key left of the composition (간 and ㅏ commit 가).
    pub splits: bool,
    /// The input method composed nothing: it showed only the text it committed, and that text
    /// is ASCII, what the key writes itself (2-Set Korean shows a space as composing and commits
    /// it unchanged). The commit is typed text: it joins the typed run it
    /// continues as a key's text does (PowerPoint 16.114: 한, a space, 1, 2 and a space are two
    /// steps, 한 and the run).
    pub typed: bool,
}

/// Whether a composition that something other than the input method ends is kept or dropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// The composing text is written as one replace.
    Commit,
    /// The composing text is dropped; nothing is written.
    Cancel,
}

/// What ends a composition without the input method's own `Commit` or empty `Preedit`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    Undo,
    Redo,
    AgentEdit,
    OutsideEdit,
    Click,
    SelectionChange,
    LeaveWords,
    Caret,
    Enter,
    Escape,
    FocusLost,
    InputSource,
}

impl Trigger {
    /// Every trigger, so a test can walk the table.
    pub const ALL: [Trigger; 12] = [
        Trigger::Undo,
        Trigger::Redo,
        Trigger::AgentEdit,
        Trigger::OutsideEdit,
        Trigger::Click,
        Trigger::SelectionChange,
        Trigger::LeaveWords,
        Trigger::Caret,
        Trigger::Enter,
        Trigger::Escape,
        Trigger::FocusLost,
        Trigger::InputSource,
    ];

    /// What the trigger does to the composing text. This is the one place that decides it:
    /// composing letters are never lost unless PowerPoint's measured behaviour for the trigger
    /// is to drop them.
    #[must_use]
    pub const fn ending(self) -> Ending {
        match self {
            Trigger::Undo
            | Trigger::Redo
            | Trigger::AgentEdit
            | Trigger::OutsideEdit
            | Trigger::Click
            | Trigger::SelectionChange
            | Trigger::LeaveWords
            | Trigger::Caret
            | Trigger::Enter
            | Trigger::Escape
            | Trigger::FocusLost
            | Trigger::InputSource => Ending::Commit,
        }
    }
}

/// What a key or text event ends a standing composition as, when it reaches the words.
#[must_use]
pub fn trigger_of(event: &Event) -> Option<Trigger> {
    match event {
        Event::Text(_) | Event::Paste(_) => Some(Trigger::Caret),
        Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } => Some(match key {
            Key::Enter => Trigger::Enter,
            Key::Escape => Trigger::Escape,
            Key::A if modifiers.command => Trigger::SelectionChange,
            _ => Trigger::Caret,
        }),
        _ => None,
    }
}

/// How a composition ended by something other than the input method left its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ended {
    /// The composing text is written, with the texts it showed before it.
    Committed { text: String, steps: Steps },
    /// The composing text is dropped.
    Cancelled,
}

/// Whether `committed` is `before` with the final consonant of its last syllable taken off,
/// whole or in part (간 to 가, 닭 to 달): what a key that starts the next syllable with that
/// consonant leaves.
fn split_off(before: &str, committed: &str) -> bool {
    const FIRST: u32 = 0xAC00;
    const LAST: u32 = 0xD7A3;
    const FINALS: u32 = 28;
    let (mut b, mut c) = (before.chars(), committed.chars());
    let (Some(last_b), Some(last_c)) = (b.next_back(), c.next_back()) else {
        return false;
    };
    let (sb, sc) = (u32::from(last_b), u32::from(last_c));
    b.as_str() == c.as_str()
        && (FIRST..=LAST).contains(&sb)
        && (FIRST..=LAST).contains(&sc)
        && (sb - FIRST) / FINALS == (sc - FIRST) / FINALS
        && !(sb - FIRST).is_multiple_of(FINALS)
        && (sc - FIRST) % FINALS < (sb - FIRST) % FINALS
}

/// Whether `text` is Hangul alone: syllables and jamo, as an input method composes them.
fn hangul(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| is_hangul_codepoint(u32::from(c)))
}

/// What the words being typed keep of an input method's work besides the composition itself,
/// which their owner holds and hands to each call: the texts it showed, how the last commit
/// ended, and what the platform is still to be told.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Composer {
    /// The text the composer itself committed when it ended the last composition: the input
    /// method's own `Commit` of the same text that follows is dropped, once.
    committed: Option<String>,
    /// The input method's composition has to be interrupted in the next frame's output.
    interrupt: bool,
    /// The texts the composition showed before the one it shows now, oldest first.
    shown: Vec<String>,
    /// Whether the composition's first text came from the key that committed the one before it.
    joins: bool,
    /// The composition the input method just emptied, as [`Composer::shown`] with its last
    /// text and [`Composer::joins`]: the `Commit` that follows an empty `Preedit` takes its
    /// steps from it.
    emptied: Option<(Vec<String>, bool)>,
    /// Whether the commit just made was ended by a key that starts the next composition (the
    /// syllable stood or a key split it, and nothing followed it): the composition that starts
    /// next, with nothing typed in between, joins it.
    split: bool,
    /// The text the input method just committed of a composition, until the next typed text:
    /// macOS hands the key that ended a dead key's composition on with the committed text in
    /// front of its own (⌥E, then X: the accent is committed, then the key's text is ´x).
    echo: Option<String>,
}

impl Composer {
    /// A `Preedit` of `text` with the clause `active` being converted. It changes what is
    /// composing and writes nothing; the empty one drops the composition (a composition
    /// committed arrives as the empty one followed by the `Commit`).
    pub fn preedit(
        &mut self,
        composition: &mut Option<Composition>,
        text: &str,
        active: Option<&Range<usize>>,
    ) {
        if text.is_empty() {
            // Dropped, or about to be committed: its texts wait for the `Commit`.
            if let Some(composition) = composition.take() {
                let mut shown = std::mem::take(&mut self.shown);
                shown.push(composition.text);
                self.emptied = Some((shown, self.joins));
            }
            return;
        }
        // A text composing again: a commit of the text ended before is the input method's own
        // from here on. The empty `Preedit` before a commit (macOS sends the pair) keeps it.
        self.committed = None;
        self.emptied = None;
        self.echo = None;
        match composition {
            Some(composition) => {
                if composition.text != text {
                    let before = std::mem::replace(&mut composition.text, text.to_owned());
                    self.shown.push(before);
                }
                composition.active = active.cloned();
            }
            None => {
                self.shown.clear();
                self.joins = std::mem::take(&mut self.split);
                *composition = Some(Composition {
                    text: text.to_owned(),
                    active: active.cloned(),
                });
            }
        }
    }

    /// The input method's `Commit` of `text`: the steps to write it with, or nothing for the
    /// duplicate of a text the composer committed itself. An empty commit writes nothing and
    /// drops what is composing, as the empty `Preedit` does (Safari's page sends it alone when
    /// the last jamo is taken back).
    pub fn commit(&mut self, composition: &mut Option<Composition>, text: &str) -> Option<Steps> {
        if text.is_empty() {
            if composition.take().is_some() {
                self.shown.clear();
            }
            self.emptied = None;
            return None;
        }
        let composed = match composition.take() {
            Some(composition) => {
                let mut shown = std::mem::take(&mut self.shown);
                shown.push(composition.text);
                Some((shown, self.joins))
            }
            None => self.emptied.take(),
        };
        self.emptied = None;
        self.echo = None;
        if self.committed.take().as_deref() == Some(text) {
            return None;
        }
        self.echo = composed.is_some().then(|| text.to_owned());
        let mut stood_commit = false;
        let steps = composed.map_or_else(Steps::default, |(mut shown, joins)| {
            // The committed text is the last one shown, or one more (a conversion).
            let stood = shown.last().is_some_and(|last| last == text);
            if stood {
                shown.pop();
            }
            let typed = stood && shown.is_empty() && text.is_ascii();
            // A key that takes the syllable's final consonant to the next syllable shows the
            // syllable without it and commits that at once (간 and ㅏ: 가).
            let splits = stood && shown.last().is_some_and(|b| split_off(b, text));
            // The key that committed a Hangul text may start the next composition; a text the
            // key added (a space) ends it.
            stood_commit = stood && hangul(text);
            Steps {
                texts: shown.into_iter().filter(|t| hangul(t)).collect(),
                joins,
                splits,
                typed,
            }
        });
        self.split = stood_commit;
        Some(steps)
    }

    /// Ends the composition the way `trigger` ends it, and asks for the input method's own
    /// composition to be interrupted in the next frame's output either way. Nothing without a
    /// composition.
    pub fn end(
        &mut self,
        composition: &mut Option<Composition>,
        trigger: Trigger,
    ) -> Option<Ended> {
        let composition = composition.take()?;
        self.interrupt = true;
        self.echo = None;
        let (shown, joins) = (std::mem::take(&mut self.shown), self.joins);
        (self.split, self.emptied) = (false, None);
        Some(match trigger.ending() {
            Ending::Cancel => Ended::Cancelled,
            Ending::Commit => {
                self.committed = Some(composition.text.clone());
                Ended::Committed {
                    text: composition.text,
                    steps: Steps {
                        texts: shown.into_iter().filter(|t| hangul(t)).collect(),
                        joins,
                        splits: false,
                        typed: false,
                    },
                }
            }
        })
    }

    /// Something typed that is not the input method's: what its last commit left open closes.
    pub fn typed(&mut self) {
        self.split = false;
        self.emptied = None;
    }

    /// The part of typed `text` to write: without the text the input method committed just
    /// before it, when the platform repeats that commit in front of the key's own text (macOS,
    /// a dead key followed by a letter it does not go on: the commit ´, then the text ´x).
    /// Anything else is written whole. The commit is looked for once, by the first text after it.
    pub fn typed_text<'t>(&mut self, text: &'t str) -> &'t str {
        match self.echo.take() {
            Some(echo) if text.len() > echo.len() && text.starts_with(&echo) => &text[echo.len()..],
            _ => text,
        }
    }

    /// The text the composer committed itself is no longer waiting for its duplicate.
    pub fn forget_commit(&mut self) {
        self.committed = None;
    }

    /// Whether the input method's composition has to be interrupted, once.
    pub fn take_interrupt(&mut self) -> bool {
        std::mem::take(&mut self.interrupt)
    }
}
