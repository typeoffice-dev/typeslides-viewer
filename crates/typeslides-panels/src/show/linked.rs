//! Presentations a link opened in a show, each played as a show of its own over the show that
//! linked it (viewer.md 「연결된 프레젠테이션」).
//!
//! A file link or a hyperlink to a presentation pressed in a show opens that presentation at once
//! as a show of its own, at its first slide or at the slide the link names; ending it (Escape,
//! 「쇼 마침」, a press past its end screen) closes it and the show that linked it is back on the
//! linking slide, as it stood. A link pressed inside a linked show opens the next one over it,
//! and ending that one goes back to the linked show on the slide that linked it (measured in
//! PowerPoint 16.114: `testing/powerpoint-probes/linked-show`). The viewer lets at most
//! [`LINKED_DEPTH`] stand over the presentation shown.
//!
//! **Values in, answers out.** The app reads and builds the linked presentation through its own
//! session and hands the build here ([`LinkedShow::new`]); this module keeps what the show of
//! each one stands on: the build, the view, the show state, a canvas and the slide. While one
//! runs, the app hands the top one's [`ShowParts`] to the [`super::ShowCx`] it builds in place of
//! its own presentation's, so the same show draws it and reads the same keys and presses; an
//! [`super::ShowAnswer::Ended`] of that call is the linked show's end, and the app takes it off
//! ([`LinkedShows::pop`]) and lets its session go. The show that linked it is not touched while
//! the linked one runs.
//!
//! **Live editing.** A linked presentation is the app's to read, never to edit: an edit of the
//! presentation shown reaches its own show through [`crate::DeckView::rebuilt`] and nothing
//! here. A linked show draws through a canvas of its own, which shares the window's decoded
//! pictures, so nothing of the presentation shown is drawn again or dropped when one opens or
//! ends.
//!
//! Bound: at most [`LINKED_DEPTH`] linked shows, each one build, one show state and one canvas
//! state ([`typeslides_canvas::SlideCache`] bounds its pictures); all released when they end.

use std::sync::Arc;

use typeslides_canvas::{CanvasState, ImageCache};
use typeslides_playback::PlayerId;

use super::media_frame::{HostCommand, MediaHost};
use super::state::{ShowState, View};
use crate::SlidesShownOf;
use typecore_panels::shown::Shown;
use typecore_panels::web_address::WebAddress;

/// How many linked shows may stand over the show of the presentation shown: a link pressed in
/// the deepest one opens nothing. Each linked presentation is read within the read limits of a
/// presentation the person opens, which are sized so that one presentation stays within the
/// app's memory budget (the session's `DESKTOP_READ_LIMITS` and `BROWSER_READ_LIMITS`). On
/// the desktop two stand over the one shown, three such presentations at worst, which covers the
/// two levels PowerPoint 16.114 was measured to play (a linked show linking a third presentation). A
/// browser page addresses at most 4 GiB and one presentation at its limits costs about 1.7 GiB,
/// so one stands there. A deck is untrusted input, and two decks that link each other would
/// otherwise open each other without end.
#[cfg(not(target_arch = "wasm32"))]
pub const LINKED_DEPTH: usize = 2;
/// How many linked shows may stand over the show of the presentation shown in a browser page
/// (see the desktop's).
#[cfg(target_arch = "wasm32")]
pub const LINKED_DEPTH: usize = 1;

/// How far apart the slide numbers of the players of two shows stand in the media host: a
/// linked show's players are numbered past every slide the show under it can hold.
const PLAYERS_APART: usize = 1 << 24;

/// The app's media host as the linked show `depth` deep (from 1) plays through it: the
/// players of that show are told apart from those of the shows under it, whose players they
/// would otherwise take over when both decks hold media on a slide of the same number.
pub struct LinkedMedia<'a> {
    inner: &'a dyn MediaHost,
    offset: usize,
}

impl<'a> LinkedMedia<'a> {
    /// `inner` for the linked show `depth` deep.
    #[must_use]
    pub fn new(inner: &'a dyn MediaHost, depth: usize) -> Self {
        LinkedMedia {
            inner,
            offset: depth * PLAYERS_APART,
        }
    }

    fn outward(&self, id: PlayerId) -> PlayerId {
        match id {
            PlayerId::Media { slide, spid } => PlayerId::Media {
                slide: slide + self.offset,
                spid,
            },
            PlayerId::Transition { slide } => PlayerId::Transition {
                slide: slide + self.offset,
            },
            PlayerId::Link { slide, spid } => PlayerId::Link {
                slide: slide + self.offset,
                spid,
            },
            PlayerId::Effect { slide, sound, play } => PlayerId::Effect {
                slide: slide + self.offset,
                sound,
                play,
            },
        }
    }

    /// The show's own id of a player the host reports, `None` for one of another show.
    fn inward(&self, id: PlayerId) -> Option<PlayerId> {
        let own = |slide: usize| {
            (slide >= self.offset && slide < self.offset + PLAYERS_APART)
                .then(|| slide - self.offset)
        };
        Some(match id {
            PlayerId::Media { slide, spid } => PlayerId::Media {
                slide: own(slide)?,
                spid,
            },
            PlayerId::Transition { slide } => PlayerId::Transition { slide: own(slide)? },
            PlayerId::Link { slide, spid } => PlayerId::Link {
                slide: own(slide)?,
                spid,
            },
            PlayerId::Effect { slide, sound, play } => PlayerId::Effect {
                slide: own(slide)?,
                sound,
                play,
            },
        })
    }
}

impl MediaHost for LinkedMedia<'_> {
    fn command(&self, command: HostCommand) {
        let command = match command {
            HostCommand::Start {
                id,
                file,
                kind,
                from,
                gain,
                looped,
                full_screen,
                captions,
                display,
            } => HostCommand::Start {
                id: self.outward(id),
                file,
                kind,
                from,
                gain,
                looped,
                full_screen,
                captions,
                display,
            },
            HostCommand::Pause { id, at } => HostCommand::Pause {
                id: self.outward(id),
                at,
            },
            HostCommand::Resume { id, from } => HostCommand::Resume {
                id: self.outward(id),
                from,
            },
            HostCommand::Seek { id, to } => HostCommand::Seek {
                id: self.outward(id),
                to,
            },
            HostCommand::Gain { id, gain } => HostCommand::Gain {
                id: self.outward(id),
                gain,
            },
            HostCommand::Stop { id } => HostCommand::Stop {
                id: self.outward(id),
            },
            HostCommand::Display { id, display } => HostCommand::Display {
                id: self.outward(id),
                display,
            },
            HostCommand::Place { id, rect, origin } => HostCommand::Place {
                id: self.outward(id),
                rect,
                origin,
            },
            HostCommand::Camera {
                slide,
                spid,
                rect,
                origin,
            } => HostCommand::Camera {
                slide: slide + self.offset,
                spid,
                rect,
                origin,
            },
        };
        self.inner.command(command);
    }

    fn plays_online(&self, address: &WebAddress) -> bool {
        self.inner.plays_online(address)
    }

    fn ended(&self) -> Vec<PlayerId> {
        self.inner
            .ended()
            .into_iter()
            .filter_map(|id| self.inward(id))
            .collect()
    }

    fn closed(&self) -> Vec<PlayerId> {
        self.inner
            .closed()
            .into_iter()
            .filter_map(|id| self.inward(id))
            .collect()
    }

    fn lengths(&self) -> Vec<(PlayerId, f64)> {
        self.inner
            .lengths()
            .into_iter()
            .filter_map(|(id, ms)| Some((self.inward(id)?, ms)))
            .collect()
    }

    fn hides_show(&self) -> bool {
        self.inner.hides_show()
    }

    fn tells_begin(&self) -> bool {
        self.inner.tells_begin()
    }

    fn began(&self) -> Vec<PlayerId> {
        self.inner
            .began()
            .into_iter()
            .filter_map(|id| self.inward(id))
            .collect()
    }

    fn wants_focus(&self) -> bool {
        self.inner.wants_focus()
    }

    fn closing(&self) -> bool {
        self.inner.closing()
    }
}

/// The parts of a presentation's show a [`super::ShowCx`] borrows: its build, the view, the
/// show in progress, the canvas and the slide shown.
pub struct ShowParts<'a> {
    pub shown: Option<&'a Shown>,
    pub view: &'a mut View,
    pub show: &'a mut Option<ShowState>,
    pub canvas: &'a mut CanvasState,
    pub slide: &'a mut usize,
}

/// A presentation a link opened, played as a show of its own.
pub struct LinkedShow {
    shown: Shown,
    /// The name the window's title and the presenter view give it.
    name: String,
    /// The slide it starts on, from 0.
    start: usize,
    view: View,
    show: Option<ShowState>,
    canvas: CanvasState,
    slide: usize,
}

impl LinkedShow {
    /// The presentation built as `shown`, named `name`, to be played from the slide `start`
    /// (from 0; past the last slide, the last). Its pictures are decoded into `images`, the
    /// window's, when given.
    #[must_use]
    pub fn new(shown: Shown, name: String, start: usize, images: Option<Arc<ImageCache>>) -> Self {
        let mut canvas = CanvasState::default();
        if let Some(images) = images {
            canvas.share_images(images);
        }
        let count = shown.built().map_or(0, |b| b.deck.slides.len());
        let start = start.min(count.saturating_sub(1));
        LinkedShow {
            shown,
            name,
            start,
            view: View::Normal,
            show: None,
            canvas,
            slide: start,
        }
    }

    /// The name of the linked presentation.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The build of the linked presentation.
    #[must_use]
    pub fn shown(&self) -> &Shown {
        &self.shown
    }

    /// The slide its show was started on, from 0.
    #[must_use]
    pub fn start(&self) -> usize {
        self.start
    }

    /// Whether its show runs: from the moment the app started it to its end.
    #[must_use]
    pub fn running(&self) -> bool {
        self.show.is_some()
    }

    /// The show in progress, `None` before it starts and once it ended.
    #[must_use]
    pub fn show(&self) -> Option<&ShowState> {
        self.show.as_ref()
    }

    /// The show in progress, to change.
    pub fn show_mut(&mut self) -> Option<&mut ShowState> {
        self.show.as_mut()
    }

    /// The view its show runs in.
    #[must_use]
    pub fn view(&self) -> View {
        self.view
    }

    /// The parts a [`super::ShowCx`] borrows to play it.
    pub fn parts(&mut self) -> ShowParts<'_> {
        ShowParts {
            shown: Some(&self.shown),
            view: &mut self.view,
            show: &mut self.show,
            canvas: &mut self.canvas,
            slide: &mut self.slide,
        }
    }
}

/// The linked shows standing over the show of the presentation shown, the last one on top.
#[derive(Default)]
pub struct LinkedShows {
    stack: Vec<LinkedShow>,
}

impl LinkedShows {
    /// Whether no linked show stands.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.stack.is_empty()
    }

    /// How many linked shows stand.
    #[must_use]
    pub fn depth(&self) -> usize {
        self.stack.len()
    }

    /// Whether one more may open ([`LINKED_DEPTH`]).
    #[must_use]
    pub fn can_open(&self) -> bool {
        self.stack.len() < LINKED_DEPTH
    }

    /// Puts `linked` on top, whose show the app starts next; gives it back when
    /// [`LINKED_DEPTH`] already stand.
    ///
    /// # Errors
    ///
    /// `linked` itself, when no more may open.
    pub fn push(&mut self, linked: LinkedShow) -> Result<(), Box<LinkedShow>> {
        if !self.can_open() {
            return Err(Box::new(linked));
        }
        self.stack.push(linked);
        Ok(())
    }

    /// The linked show on top: the one a show call plays.
    #[must_use]
    pub fn top(&self) -> Option<&LinkedShow> {
        self.stack.last()
    }

    /// The linked show on top, to play.
    pub fn top_mut(&mut self) -> Option<&mut LinkedShow> {
        self.stack.last_mut()
    }

    /// Takes the linked show on top off, once its show ended: the one under it, or the show of
    /// the presentation shown, is played again where it stood.
    pub fn pop(&mut self) -> Option<LinkedShow> {
        self.stack.pop()
    }

    /// Takes every linked show off, the top one first: the show of the presentation shown ended
    /// or another presentation is shown.
    pub fn clear(&mut self) -> Vec<LinkedShow> {
        let mut all = std::mem::take(&mut self.stack);
        all.reverse();
        all
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    /// A media host that notes the commands it is given and reports what it is told to.
    #[derive(Default)]
    struct Noting {
        commands: Mutex<Vec<HostCommand>>,
        ended: Mutex<Vec<PlayerId>>,
    }

    impl MediaHost for Noting {
        fn command(&self, command: HostCommand) {
            self.commands.lock().unwrap().push(command);
        }

        fn ended(&self) -> Vec<PlayerId> {
            std::mem::take(&mut *self.ended.lock().unwrap())
        }
    }

    /// A linked show's players reach the host apart from the players of the show under it, and
    /// what the host reports of them comes back under their own ids; the others' are not its.
    #[test]
    fn a_linked_shows_players_stand_apart_from_the_ones_under_it() {
        let host = Noting::default();
        let linked = LinkedMedia::new(&host, 1);
        let own = PlayerId::Media {
            slide: 1,
            spid: "5".to_owned(),
        };
        linked.command(HostCommand::Pause {
            id: own.clone(),
            at: 0.0,
        });
        let sent = host.commands.lock().unwrap().clone();
        let HostCommand::Pause { id, .. } = &sent[0] else {
            panic!("a pause: {sent:?}");
        };
        assert_ne!(*id, own, "told apart from slide 1 of the show under it");
        host.ended.lock().unwrap().extend([
            id.clone(),
            PlayerId::Media {
                slide: 1,
                spid: "5".to_owned(),
            },
        ]);
        assert_eq!(linked.ended(), vec![own], "only its own, under its own id");
    }
}
