//! Two slide areas of one deck side by side in a native window, through the embedding API:
//! the left one shows a slide at rest in read mode, the right one plays the show.
//!
//!   SLIDEGLANCE_FONTS=<font folder> cargo run -p slideglance-embed --example two_views -- deck.pptx
//!
//! → and ← move the show; [ and ] the slide on the left. Events are printed as they come.

use std::sync::Arc;

use eframe::egui::{self, Key};
use slideglance_canvas::Mode;
use slideglance_embed::{Host, SlideView};
use slideglance_font::{AppFonts, DirectorySource};
use slideglance_pptx::ReadLimits;

struct TwoViews {
    host: Host,
    left: SlideView,
    right: SlideView,
}

impl eframe::App for TwoViews {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let (forward, back, next, previous) = ui.input(|i| {
            (
                i.key_pressed(Key::ArrowRight),
                i.key_pressed(Key::ArrowLeft),
                i.key_pressed(Key::CloseBracket),
                i.key_pressed(Key::OpenBracket),
            )
        });
        if forward || back {
            self.right.step(&self.host, forward);
        }
        let slides = self.host.slides().max(1);
        if next {
            self.left.go_to((self.left.slide() + 1) % slides);
        }
        if previous {
            self.left.go_to((self.left.slide() + slides - 1) % slides);
        }
        ui.columns(2, |columns| {
            let events = self.left.ui(&mut columns[0], &mut self.host);
            events.iter().for_each(|e| println!("left: {e:?}"));
            let events = self.right.ui(&mut columns[1], &mut self.host);
            events.iter().for_each(|e| println!("right: {e:?}"));
        });
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let deck = std::env::args().nth(1).ok_or("name a PPTX file")?;
    let fonts = match std::env::var_os("SLIDEGLANCE_FONTS") {
        Some(dir) => Some(Arc::new(AppFonts::new(DirectorySource::new(dir))?)),
        None => None,
    };
    let mut host = Host::new(fonts);
    host.open_pptx(std::fs::read(&deck)?, &ReadLimits::default())?;
    let mut left = host.view();
    left.set_mode(Mode::Read);
    let mut right = host.view();
    right.start_show(&host);
    eframe::run_native(
        "SlideGlance embedding",
        eframe::NativeOptions::default(),
        Box::new(|_| Ok(Box::new(TwoViews { host, left, right }))),
    )?;
    Ok(())
}
