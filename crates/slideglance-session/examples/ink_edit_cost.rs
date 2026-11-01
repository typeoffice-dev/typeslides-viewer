//! Usage: ink_edit_cost <deck.pptx> <rounds>
//!
//! Measures what one ink edit costs through the session's fast path (viewer.md 「실시간 편집
//! 경로」, 잉크 편집 하나): a copy of `deck.pptx` beside it is viewed, then `rounds` times a pen
//! stroke is added to its first slide and taken out again, each a `Session::set_slide_ink` call
//! that writes the PPTX file and builds the one slide again. Prints each call's time, the
//! session's work counters around the first add, and the median of each kind. Text is measured in the app font set in `$SLIDEGLANCE_FONTS` when set.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Instant;

use slideglance_doc::InkEdit;
use slideglance_font::{AppFonts, DirectorySource};
use slideglance_model::ink::{InkBrush, InkPoint, InkTrace};
use slideglance_pptx::{PackageOrigin, ReadLimits};
use slideglance_session::Session;

fn stroke() -> Vec<InkTrace> {
    let points = (0..40)
        .map(|i| InkPoint {
            x: 1_000_000.0 + f64::from(i) * 50_000.0,
            y: 2_000_000.0 + f64::from(i % 5) * 20_000.0,
            pressure: Some(0.75),
        })
        .collect();
    vec![InkTrace {
        brush: InkBrush::default(),
        points,
    }]
}

fn median(mut ms: Vec<f64>) -> f64 {
    ms.sort_by(f64::total_cmp);
    ms[ms.len() / 2]
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let [_, deck, rounds] = args.as_slice() else {
        eprintln!("usage: ink_edit_cost <deck.pptx> <rounds>");
        return ExitCode::from(2);
    };
    let Ok(rounds) = rounds.parse::<usize>() else {
        eprintln!("ink_edit_cost: {rounds} is not a count");
        return ExitCode::from(2);
    };
    let copy = PathBuf::from(format!("{deck}.ink-cost.pptx"));
    if let Err(e) = std::fs::copy(deck, &copy) {
        eprintln!("ink_edit_cost: {deck}: {e}");
        return ExitCode::FAILURE;
    }
    let fonts = std::env::var_os("SLIDEGLANCE_FONTS")
        .and_then(|dir| AppFonts::new(DirectorySource::new(PathBuf::from(dir))).ok())
        .map(Arc::new);
    let opened = Instant::now();
    let origin = PackageOrigin::File(copy.clone());
    let mut session = match Session::view_pptx(origin, &ReadLimits::default(), fonts) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("ink_edit_cost: {e}");
            return ExitCode::FAILURE;
        }
    };
    println!(
        "opened and built in {:.1} ms",
        opened.elapsed().as_secs_f64() * 1e3
    );
    let (mut adds, mut removes) = (Vec::new(), Vec::new());
    for round in 0..rounds {
        let work_before = session.work();
        let at = Instant::now();
        let added = match session.set_slide_ink(0, &[InkEdit::Add { traces: stroke() }]) {
            Ok(saved) => saved.added,
            Err(e) => {
                eprintln!("ink_edit_cost: add: {e}");
                return ExitCode::FAILURE;
            }
        };
        adds.push(at.elapsed().as_secs_f64() * 1e3);
        if round == 0 {
            println!("work before the first add: {work_before:?}");
            println!("work after the first add:  {:?}", session.work());
        }
        let Some(asset) = added.into_iter().next() else {
            eprintln!("ink_edit_cost: the add named no part");
            return ExitCode::FAILURE;
        };
        let at = Instant::now();
        if let Err(e) = session.set_slide_ink(0, &[InkEdit::Remove { asset }]) {
            eprintln!("ink_edit_cost: remove: {e}");
            return ExitCode::FAILURE;
        }
        removes.push(at.elapsed().as_secs_f64() * 1e3);
        println!(
            "round {round}: add {:.1} ms, remove {:.1} ms",
            adds[round], removes[round]
        );
    }
    println!(
        "median of {rounds}: add {:.1} ms, remove {:.1} ms",
        median(adds),
        median(removes)
    );
    let _ = std::fs::remove_file(&copy);
    ExitCode::SUCCESS
}
