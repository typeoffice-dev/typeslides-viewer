//! The slide sorter: every slide as a picture in a grid, the slide shown marked
//! ([`typeslides_panels::slide_sorter`], the grid both apps place). A press picks a slide, a
//! double press or Enter opens it in the normal view (the command 「기본」), and the arrow keys
//! step across the grid. The viewer gives the grid its slide menu and its empty-deck notice, and
//! frames it with its top bar and the show bar.

use std::collections::BTreeSet;
use std::sync::Arc;

use egui::Ui;
use typecore_look::Icon;
use typecore_look::widgets::{Notice, Surface, WindowLayout};
use typecore_panels::PanelEnv;
use typeslides_panels::{
    SlidesShownOf, SorterAnswer, SorterKey, SorterOptions, slide_sorter, sorter_key,
};

use crate::Viewer;
use crate::commands::ViewerCommand;
use crate::commands::{Command, Notation};
use crate::hiding::slide_menu_rows;
use crate::keys::{VIEWER_SLIDES_EMPTY_TITLE, VIEWER_SLIDES_EMPTY_TITLE__HINT};
use typecore_app::dispatch::DispatchCore;
use typecore_app::hosts::HostsCore;

impl Viewer {
    /// The slide sorter.
    pub(crate) fn sorter(&mut self, ui: &mut Ui) {
        self.sorter_keys(ui);
        let ctx = ui.ctx().clone();
        let mut layout = WindowLayout::new(ui, "sorter");
        self.top_bar(&ctx, &mut layout);
        layout.body(Surface::Workspace, |ui| {
            self.grid(ui);
            self.show_bar(ui);
        });
    }

    /// The grid alone, in a frameless viewer: every slide as a picture on the workspace surface,
    /// with no toolbar, status bar or message bar around it.
    pub(crate) fn frameless_sorter(&mut self, ui: &mut Ui) {
        self.sorter_keys(ui);
        WindowLayout::new(ui, "sorter").body(Surface::Workspace, |ui| self.grid(ui));
    }

    fn sorter_keys(&mut self, ui: &Ui) {
        match sorter_key(ui, &self.slides.deck_view) {
            Some(SorterKey::Go(slide)) => self.go_to(slide),
            Some(SorterKey::Open) => {
                self.run(ui.ctx(), Command::Product(ViewerCommand::Normal));
            }
            None => {}
        }
    }

    fn grid(&mut self, ui: &mut Ui) {
        let Some(shown) = &self.app.shown() else {
            return;
        };
        let (Some(built), Some(Ok(_))) = (shown.built(), shown.deck_fonts()) else {
            return;
        };
        if built.deck.slides.is_empty() {
            let empty = Notice::new(self.app.l10n().text(VIEWER_SLIDES_EMPTY_TITLE))
                .icon(self.app.look(), Icon::SlideText)
                .hint(self.app.l10n().text(VIEWER_SLIDES_EMPTY_TITLE__HINT));
            ui.add(empty);
            return;
        }
        let deck = Arc::clone(&built.deck);
        let copy = self.enabled(Command::Product(ViewerCommand::CopySlideLocation));
        let notation = Notation::of(ui.ctx());
        let l10n = &self.app.l10n();
        let menu =
            |targets: &BTreeSet<usize>| slide_menu_rows(l10n, notation, &deck, targets, copy);
        let env = PanelEnv {
            look: self.app.look(),
            l10n,
            form: self.form(),
            waits: self.app.font_downloads(),
        };
        let options = SorterOptions {
            menu: &menu,
            editing: false,
        };
        let answers = slide_sorter(ui, shown, &mut self.slides.deck_view, &env, &options);
        let ctx = ui.ctx().clone();
        // A slide opened is the frame's last answer to act on: it leaves the sorter.
        let opened = answers.iter().rev().find_map(|a| match a {
            SorterAnswer::Open(slide) => Some(*slide),
            _ => None,
        });
        for answer in answers {
            match answer {
                SorterAnswer::Pick { slide, modifiers } if opened.is_none() => {
                    self.pick_slide(slide, modifiers);
                }
                SorterAnswer::Menu { slide, row } => self.tile_menu_pressed(&ctx, slide, row),
                // The viewer drags nothing: it gives the sorter no editing.
                SorterAnswer::Pick { .. }
                | SorterAnswer::Open(_)
                | SorterAnswer::Reorder { .. }
                | SorterAnswer::MoveSection { .. } => {}
            }
        }
        if let Some(index) = opened {
            self.slides.deck_view.picked.clear();
            self.go_to(index);
            self.run(&ctx, Command::Product(ViewerCommand::Normal));
        }
    }
}
