//! Usage: open_cost <deck.pptx> <rounds>
//!
//! Measures what opening a PPTX file costs a session (viewer.md 「성능」, first paint): `rounds`
//! times a session views `deck.pptx`, which reads the package, imports it and builds every slide,
//! the way a window's session thread does it. Prints each round's time, the session's work
//! counters of the last, the size of the process before and after the rounds (the resident
//! size, in MB) and the median time. Text is measured in the app font set in `$SLIDEGLANCE_FONTS`
//! when set.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Instant;

use slideglance_font::{AppFonts, DirectorySource};
use slideglance_session::SlidesSession;
use typecore_package::ReadLimits;
use typecore_package::deferred::PackageOrigin;
use typecore_session::Session;

/// The resident size of this process in MB, read from `ps`.
fn resident_mb() -> f64 {
    let pid = std::process::id().to_string();
    std::process::Command::new("/bin/ps")
        .args(["-o", "rss=", "-p", &pid])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|t| t.trim().parse::<f64>().ok())
        .map_or(0.0, |kb| kb / 1024.0)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let [_, deck, rounds] = args.as_slice() else {
        eprintln!("usage: open_cost <deck.pptx> <rounds>");
        return ExitCode::from(2);
    };
    let Ok(rounds) = rounds.parse::<usize>() else {
        eprintln!("open_cost: {rounds} is not a count");
        return ExitCode::from(2);
    };
    let fonts = std::env::var_os("SLIDEGLANCE_FONTS")
        .and_then(|dir| AppFonts::new(DirectorySource::new(PathBuf::from(dir))).ok())
        .map(Arc::new);
    println!("resident before: {:.0} MB", resident_mb());
    let mut times = Vec::new();
    for round in 0..rounds {
        let at = Instant::now();
        let session = match Session::view_pptx(
            PackageOrigin::File(PathBuf::from(deck)),
            &ReadLimits::default(),
            fonts.clone(),
        ) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("open_cost: {e}");
                return ExitCode::FAILURE;
            }
        };
        let ms = at.elapsed().as_secs_f64() * 1e3;
        times.push(ms);
        println!("round {round}: {ms:.0} ms");
        if round + 1 == rounds {
            println!("work: {:?}", session.work());
            println!("resident with the session: {:.0} MB", resident_mb());
        }
        drop(session);
    }
    println!("resident after: {:.0} MB", resident_mb());
    times.sort_by(f64::total_cmp);
    println!("median of {rounds}: {:.0} ms", times[times.len() / 2]);
    ExitCode::SUCCESS
}
