//! A first build followed from another thread reports its step and the slides it built, and the
//! builds after it report nothing and do the work an unfollowed session does.

mod common;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use common::deck_copy;
use slideglance_doc::DeckModel;
use slideglance_session::SlidesSession;
use typecore_registry::{BuildPhase, BuildProgress};
use typecore_session::BuildState;
use typecore_session::Session;

const K: usize = 4;

/// Reads `progress` from another thread until stopped, keeping every state it read that
/// differs from the one before.
struct Sampler {
    stop: Arc<AtomicBool>,
    seen: Arc<Mutex<Vec<Option<BuildState>>>>,
    thread: JoinHandle<()>,
}

impl Sampler {
    fn start(progress: &Arc<BuildProgress>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let (progress, halt, kept) = (Arc::clone(progress), Arc::clone(&stop), Arc::clone(&seen));
        let thread = std::thread::spawn(move || {
            while !halt.load(Ordering::Acquire) {
                let now = BuildState::of(&progress);
                let mut seen = kept.lock().unwrap();
                if seen.last() != Some(&now) {
                    seen.push(now);
                }
                drop(seen);
                std::thread::yield_now();
            }
        });
        Sampler { stop, seen, thread }
    }

    fn stop(self) -> Vec<Option<BuildState>> {
        self.stop.store(true, Ordering::Release);
        self.thread.join().unwrap();
        Arc::try_unwrap(self.seen).unwrap().into_inner().unwrap()
    }
}

fn rank(phase: BuildPhase) -> u8 {
    match phase {
        BuildPhase::Idle => 0,
        BuildPhase::Evaluating => 1,
        BuildPhase::BuildingParts => 2,
        BuildPhase::LayingOut => 3,
    }
}

/// Waits until the watch has reported a change the session took, for up to ten seconds.
fn take(s: &mut Session) -> bool {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if s.wait_for_changes(Duration::from_millis(500)).unwrap() {
            return true;
        }
    }
    false
}

#[test]
fn a_followed_first_build_counts_its_slides_in_order_k_times() {
    let mut finals = Vec::new();
    for round in 0..K {
        let root = deck_copy(&format!("progress-open-{round}"));
        let progress = Arc::new(BuildProgress::default());
        let sampler = Sampler::start(&progress);
        let s = Session::view_following(&root, None, Some(Arc::clone(&progress))).unwrap();
        let seen = sampler.stop();
        let slides = DeckModel::of(s.built().unwrap()).deck.slides.len();
        assert_eq!(BuildState::of(&progress), None, "round {round}: finished");
        assert_eq!(progress.parts(), (slides, slides), "round {round}");
        assert!(
            seen.iter().flatten().next().is_some(),
            "round {round}: another thread read the build running: {seen:?}"
        );
        // What another thread read moved forward only: phases in order, counts never back.
        let mut last = (0, 0);
        for state in seen.iter().flatten() {
            let BuildState::Building { phase, done, total } = *state else {
                panic!("round {round}: {state:?} read while building");
            };
            assert!(done <= total || total == 0, "round {round}: {state:?}");
            let now = (rank(phase), done);
            assert!(now >= last, "round {round}: {seen:?}");
            last = now;
        }
        finals.push((progress.parts(), s.held_modules(), s.files().len()));
    }
    assert!(finals.windows(2).all(|w| w[0] == w[1]), "{finals:?}");
}

#[test]
fn the_builds_after_a_followed_first_build_report_nothing_and_cost_what_they_did() {
    let followed_root = deck_copy("progress-followed");
    let plain_root = deck_copy("progress-plain");
    let progress = Arc::new(BuildProgress::default());
    let mut followed =
        Session::view_following(&followed_root, None, Some(Arc::clone(&progress))).unwrap();
    let mut plain = Session::view(&plain_root, None).unwrap();
    assert_eq!(followed.work(), plain.work(), "following adds no work");
    let opened = progress.parts();
    let sampler = Sampler::start(&progress);
    for round in 0..K {
        for (s, root) in [(&mut followed, &followed_root), (&mut plain, &plain_root)] {
            let file = root.join("slides/two.tsx");
            let text = std::fs::read_to_string(&file).unwrap();
            let title = format!("Round {round}");
            let from = if round == 0 {
                "지역별 현황".to_string()
            } else {
                format!("Round {}", round - 1)
            };
            std::fs::write(&file, text.replacen(&from, &title, 1)).unwrap();
            assert!(take(s), "round {round}: the edit was not taken");
        }
        assert_eq!(
            followed.work(),
            plain.work(),
            "round {round}: an edit's work"
        );
    }
    let seen = sampler.stop();
    assert_eq!(seen, vec![None], "the edits reported nothing");
    assert_eq!(progress.parts(), opened);
}
