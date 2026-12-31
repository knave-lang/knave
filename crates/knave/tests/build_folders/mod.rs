use std::fs;
use std::panic::{self, AssertUnwindSafe};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use crate::support::{NotingProgram, RebuiltFolder, RunFolder, ScratchFolder, TestBinaryProbe};

const PROGRAMS_BUILT_AT_ONCE: usize = 4;
const FILES_OF_AN_UNFINISHED_BUILD: usize = 10_000;
const LONGER_THAN_A_RUN_TAKES_TO_END: Duration = Duration::from_millis(500);
const HUNG_BUILD: Duration = RunFolder::LONGEST_WAIT_FOR_RUNNING_BUILDS.saturating_mul(6);
const WORKERS_OF_A_HUNG_RUN: usize = 2;

#[test]
fn a_program_that_ran_leaves_no_build_folder() {
    let program = NotingProgram::new();
    assert_eq!(program.report_of_finding_its_folder(), "true\n");
    assert!(!program.noted_folder().exists());
}

#[test]
fn a_run_report_that_panics_leaves_no_build_folder() {
    let program = NotingProgram::new();
    let report = panic::catch_unwind(AssertUnwindSafe(|| program.report_of_printing_no_text()));
    assert!(report.is_err(), "the program prints no text");
    assert!(!program.noted_folder().exists());
}

#[test]
fn programs_of_one_name_built_at_once_each_find_their_folder() {
    let find_folder = || NotingProgram::new().report_of_finding_its_folder();
    let reports: Vec<String> = thread::scope(|scope| {
        let runs: Vec<_> = (0..PROGRAMS_BUILT_AT_ONCE)
            .map(|_| scope.spawn(find_folder))
            .collect();
        runs.into_iter()
            .map(|run| run.join().expect("the program runs"))
            .collect()
    });
    assert_eq!(reports, vec!["true\n"; PROGRAMS_BUILT_AT_ONCE]);
}

#[test]
fn a_test_may_end_while_its_worker_still_writes_a_build_folder() {
    let (started, start) = mpsc::channel();
    thread::spawn(move || {
        let folder = ScratchFolder::named("unfinished");
        started.send(()).expect("the test awaits its worker");
        let every_file_written = (0..FILES_OF_AN_UNFINISHED_BUILD)
            .all(|file| fs::write(folder.path().join(file.to_string()), "").is_ok());
        if every_file_written {
            thread::park();
        }
    });
    start.recv().expect("the worker creates its folder");
}

#[test]
fn a_run_that_ends_before_its_workers_leaves_no_build_folder() {
    let run = TestBinaryProbe::of_test(
        "build_folders::a_test_may_end_while_its_worker_still_writes_a_build_folder",
    );
    assert_eq!(run.temporary_files_left_behind(), 0);
}

#[test]
fn a_test_may_end_while_its_worker_still_creates_a_build_folder() {
    let (started, start) = mpsc::channel();
    thread::spawn(move || {
        let folder = RebuiltFolder::slow_to_delete();
        started.send(()).expect("the test awaits its worker");
        folder.rebuild_for(LONGER_THAN_A_RUN_TAKES_TO_END);
    });
    start.recv().expect("the worker creates its folder");
}

#[test]
fn a_run_that_ends_during_a_build_leaves_no_build_folder() {
    let run = TestBinaryProbe::of_test(
        "build_folders::a_test_may_end_while_its_worker_still_creates_a_build_folder",
    );
    assert_eq!(run.temporary_files_left_behind(), 0);
}

#[test]
fn a_run_awaits_its_running_builds_no_longer_than_they_take() {
    let run = TestBinaryProbe::of_test(
        "build_folders::a_test_may_end_while_its_worker_still_creates_a_build_folder",
    );
    let run_start = Instant::now();
    assert!(run.output().status.success());
    assert!(run_start.elapsed() < RunFolder::LONGEST_WAIT_FOR_RUNNING_BUILDS);
}

#[test]
#[ignore = "holds the exit of its test process, so only a child test binary runs it"]
fn a_test_may_end_while_its_worker_hangs_in_a_build() {
    let (started, start) = mpsc::channel();
    let hung_build_started = started.clone();
    thread::spawn(move || {
        RunFolder::of_process().kept_during(|| {
            hung_build_started
                .send(())
                .expect("the test awaits its worker");
            thread::sleep(HUNG_BUILD);
        });
    });
    thread::spawn(move || {
        let folder = RebuiltFolder::slow_to_delete();
        started.send(()).expect("the test awaits its worker");
        folder.rebuild_for(HUNG_BUILD);
    });
    for _ in 0..WORKERS_OF_A_HUNG_RUN {
        start.recv().expect("each worker starts its build");
    }
}

#[test]
fn a_run_that_ends_during_a_hung_build_exits_and_leaves_no_build_folder() {
    let run =
        TestBinaryProbe::of_test("build_folders::a_test_may_end_while_its_worker_hangs_in_a_build");
    let run_start = Instant::now();
    assert_eq!(run.temporary_files_left_behind(), 0);
    let run_time = run_start.elapsed();
    assert!(run_time >= RunFolder::LONGEST_WAIT_FOR_RUNNING_BUILDS);
    assert!(run_time < HUNG_BUILD, "the run took {run_time:?}");
}
