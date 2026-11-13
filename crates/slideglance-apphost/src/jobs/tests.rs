//! The runner's own behaviour, with jobs that wait for a signal the test sends.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::{JobEnd, JobRunner, JobStartError, Waker};

/// A waker that asks no window.
fn idle() -> Waker {
    Arc::new(|| {})
}

/// Polls until a job ends or two seconds pass.
fn ended<T: Send + 'static, E: Send + 'static>(
    runner: &mut JobRunner<T, E>,
) -> Vec<(super::JobId, JobEnd<T, E>)> {
    let until = Instant::now() + Duration::from_secs(2);
    loop {
        let ends = runner.poll();
        if !ends.is_empty() || Instant::now() > until {
            return ends;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn a_job_reports_its_progress_and_its_end_is_read_once() {
    let mut runner = JobRunner::<&'static str, ()>::new(1);
    let (go, gate) = mpsc::channel::<()>();
    let (reported, saw) = mpsc::channel::<()>();
    let id = runner
        .start(idle(), "test-job", 4, move |control| {
            control.report(3);
            reported.send(()).unwrap();
            gate.recv().unwrap();
            Ok("made")
        })
        .unwrap();
    saw.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(runner.progress(id).map(|p| (p.done, p.total)), Some((3, 4)));
    assert!(runner.poll().is_empty(), "no end while the job waits");
    go.send(()).unwrap();
    assert_eq!(ended(&mut runner), vec![(id, JobEnd::Done("made"))]);
    assert!(runner.is_empty());
    assert_eq!(
        runner.progress(id),
        None,
        "the entry is released at its end"
    );
    assert!(runner.poll().is_empty(), "an end is read once");
}

#[test]
fn a_failure_is_an_end_and_a_panic_is_an_interruption() {
    let mut runner = JobRunner::<(), &'static str>::new(2);
    let failing = runner.start(idle(), "test-fail", 1, |_| Err("no")).unwrap();
    assert_eq!(ended(&mut runner), vec![(failing, JobEnd::Failed("no"))]);
    let panicking = runner
        .start(idle(), "test-panic", 1, |_| -> Result<(), &'static str> {
            panic!("a job that panics")
        })
        .unwrap();
    assert_eq!(ended(&mut runner), vec![(panicking, JobEnd::Interrupted)]);
    assert!(runner.is_empty());
}

#[test]
fn a_cancelled_job_sees_it_at_its_next_check_and_its_answer_is_never_read() {
    let mut runner = JobRunner::<(), ()>::new(1);
    let (stopped, saw_stop) = mpsc::channel::<usize>();
    let (started, running) = mpsc::channel::<()>();
    let id = runner
        .start(idle(), "test-cancel", 1000, move |control| {
            started.send(()).unwrap();
            let mut steps = 0;
            while control.step(steps) {
                steps += 1;
                std::thread::sleep(Duration::from_millis(1));
            }
            stopped.send(steps).unwrap();
            Ok(())
        })
        .unwrap();
    running.recv_timeout(Duration::from_secs(2)).unwrap();
    runner.cancel(id);
    assert!(runner.is_empty());
    assert_eq!(runner.progress(id), None);
    saw_stop
        .recv_timeout(Duration::from_secs(2))
        .expect("the job stops at its next check");
}

#[test]
fn dropping_the_runner_cancels_what_runs() {
    let mut runner = JobRunner::<(), ()>::new(2);
    let (stopped, saw_stop) = mpsc::channel::<()>();
    for _ in 0..2 {
        let stopped = stopped.clone();
        runner
            .start(idle(), "test-drop", 10, move |control| {
                while !control.cancelled() {
                    std::thread::sleep(Duration::from_millis(1));
                }
                stopped.send(()).unwrap();
                Ok(())
            })
            .unwrap();
    }
    drop(runner);
    for _ in 0..2 {
        saw_stop.recv_timeout(Duration::from_secs(2)).unwrap();
    }
}

#[test]
fn the_runner_holds_at_most_its_capacity_and_many_jobs_in_a_row_leave_none() {
    let mut runner = JobRunner::<usize, ()>::new(2);
    let (go, gate) = mpsc::channel::<()>();
    let (go2, gate2) = mpsc::channel::<()>();
    runner
        .start(idle(), "test-a", 1, move |_| {
            gate.recv().unwrap();
            Ok(1)
        })
        .unwrap();
    runner
        .start(idle(), "test-b", 1, move |_| {
            gate2.recv().unwrap();
            Ok(2)
        })
        .unwrap();
    assert!(matches!(
        runner.start(idle(), "test-c", 1, |_| Ok(3)),
        Err(JobStartError::Full)
    ));
    assert_eq!(runner.len(), 2, "a refused job leaves no entry");
    go.send(()).unwrap();
    go2.send(()).unwrap();
    let mut made = Vec::new();
    while made.len() < 2 {
        for (_, end) in ended(&mut runner) {
            made.push(end);
        }
    }
    assert!(runner.is_empty());
    for round in 0..50 {
        runner
            .start(idle(), "test-again", 1, move |_| Ok(round))
            .unwrap();
        let ends = ended(&mut runner);
        assert_eq!(ends.len(), 1);
        assert_eq!(runner.len(), 0, "round {round} released its entry");
    }
}

/// The window is asked for a frame each time the job reports and once more when it ends.
#[test]
fn the_window_is_woken_at_each_report_and_at_the_end() {
    let woken = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&woken);
    let wake: Waker = Arc::new(move || {
        count.fetch_add(1, Ordering::SeqCst);
    });
    let mut runner = JobRunner::<(), ()>::new(1);
    let (go, gate) = mpsc::channel::<()>();
    let (reported, saw) = mpsc::channel::<()>();
    runner
        .start(wake, "test-wake", 2, move |control| {
            control.report(1);
            control.report(2);
            reported.send(()).unwrap();
            gate.recv().unwrap();
            Ok(())
        })
        .unwrap();
    saw.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(woken.load(Ordering::SeqCst), 2, "one frame per report");
    go.send(()).unwrap();
    assert_eq!(ended(&mut runner).len(), 1);
    let until = Instant::now() + Duration::from_secs(2);
    while woken.load(Ordering::SeqCst) < 3 && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(woken.load(Ordering::SeqCst), 3, "one frame for the end");
}
