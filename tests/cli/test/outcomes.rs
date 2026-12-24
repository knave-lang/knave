use std::fs;
use std::os::unix::fs::PermissionsExt;

use crate::support::fake_tools::{PASSTHROUGH_RUSTFMT, SILENT_RUSTC};
use crate::support::programs::{ASSERTING_PROGRAM, PADDING_TESTS};
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

const CRASHING_TESTS: &str = r#"(use prelude/test assert deftest)

(def abort (rust "std::process::abort()" (fn () unit)))

(deftest runs-first (assert true))

(deftest crashes (exit 3))

(deftest exits-cleanly (exit 0))

(deftest aborts (abort))

(deftest runs-last (assert true))
"#;

#[test]
fn test_reports_passing_failing_and_panicking_tests() {
    let sandbox = Sandbox::admitted("test_report").with_file("padding.knv", PADDING_TESTS);
    let test = sandbox.compiler(&["test", "padding.knv"]);
    assert_snapshot!(test.assert_exit_code(1).transcript());
}

#[test]
fn test_reports_a_crash_and_counts_the_tests_not_run() {
    let sandbox = Sandbox::admitted("test_crash").with_file("crash.knv", CRASHING_TESTS);
    let test = sandbox.compiler(&["test", "crash.knv"]);
    assert_snapshot!(test.assert_exit_code(1).transcript());
}

#[test]
fn test_reports_a_test_that_exits_with_zero_as_a_crash() {
    let sandbox = Sandbox::admitted("test_exit_zero").with_file("crash.knv", CRASHING_TESTS);
    let test = sandbox.compiler(&["test", "crash.knv", "--filter", "exits"]);
    assert_eq!(
        test.assert_exit_code(1).stdout(),
        "running 1 test\n\
         test crash/exits-cleanly ... CRASH\n\
         CRASH crash/exits-cleanly: the program exited with code 0\n\
         0 passed, 0 failed, 1 crashed, 0 not run\n"
    );
}

#[test]
fn test_reports_an_abort_by_its_signal() {
    let sandbox = Sandbox::admitted("test_abort").with_file("crash.knv", CRASHING_TESTS);
    let test = sandbox.compiler(&["test", "crash.knv", "--filter", "aborts"]);
    assert_eq!(
        test.assert_exit_code(1).stdout(),
        "running 1 test\n\
         test crash/aborts ... CRASH\n\
         CRASH crash/aborts: the program stopped on signal 6 (SIGABRT)\n\
         0 passed, 0 failed, 1 crashed, 0 not run\n"
    );
}

#[test]
fn test_puts_the_result_after_the_output_of_the_test() {
    let sandbox = Sandbox::admitted("test_output").with_file(
        "talking.knv",
        "(use prelude/test deftest)\n\n(deftest prints-a-line (println \"hello\"))\n\n\
         (deftest prints-a-word (print \"hello\"))\n\n\
         (deftest reads (prn (read-line)))\n",
    );
    let test = sandbox.compiler_reading("line one\n", &["test", "talking.knv"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 3 tests\n\
         test talking/prints-a-line ... hello\nok\n\
         test talking/prints-a-word ... hello\nok\n\
         test talking/reads ... (ok (some \"line one\"))\nok\n\
         3 passed, 0 failed\n"
    );
}

#[test]
fn test_checks_the_entry_main_without_running_it() {
    let sandbox = Sandbox::admitted("test_main").with_file(
        "app.knv",
        "(use prelude/test deftest)\n\n(defn main () (println \"main ran\"))\n\n(deftest calls-main (main))\n",
    );
    let test = sandbox.compiler(&["test", "app.knv"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 1 test\ntest app/calls-main ... main ran\nok\n1 passed, 0 failed\n"
    );
}

#[test]
fn test_of_a_program_with_errors_reports_them_and_runs_nothing() {
    let sandbox = Sandbox::admitted("test_errors").with_file(
        "broken.knv",
        "(use prelude/test assert deftest)\n\n(deftest pads (assert (= (missing 1) 2)))\n",
    );
    let test = sandbox.compiler(&["test", "broken.knv"]);
    test.assert_exit_code(1);
    assert_eq!(test.stdout(), "");
    assert!(test.stderr().contains("error[L0201]"), "{}", test.stderr());
}

#[test]
fn test_of_a_missing_path_is_a_usage_error() {
    let sandbox = Sandbox::admitted("test_missing_path");
    sandbox
        .compiler(&["test", "missing.knv"])
        .assert_exit_code(2);
}

#[test]
fn test_ends_quietly_when_its_reader_closes() {
    let sandbox = Sandbox::admitted("test_closed_pipe").with_file("padding.knv", PADDING_TESTS);
    sandbox
        .compiler_writing_to_a_closed_pipe(&["test", "padding.knv"])
        .assert_silent_success();
}

#[test]
#[cfg(target_os = "linux")]
fn test_reports_a_standard_output_it_cannot_write() {
    let sandbox = Sandbox::admitted("test_unwritable").with_file("padding.knv", PADDING_TESTS);
    let test = sandbox.compiler_writing_to_a_full_device(&["test", "padding.knv"]);
    assert!(
        test.assert_exit_code(2)
            .stderr()
            .starts_with("error: cannot write standard output: "),
        "{}",
        test.stderr()
    );
}

#[test]
fn assert_in_a_helper_shared_with_a_test_builds_and_runs() {
    let sandbox = Sandbox::admitted("assert_shared").with_file("shared.knv", ASSERTING_PROGRAM);
    sandbox
        .compiler(&["build", "shared.knv"])
        .assert_silent_success();
    let run = sandbox.compiler(&["run", "shared.knv"]);
    assert_eq!(run.assert_silent_success().stdout(), "passed\n");
    let test = sandbox.compiler(&["test", "shared.knv"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 1 test\ntest shared/keeps-a-positive-number ... ok\n1 passed, 0 failed\n"
    );
}

#[test]
fn test_reports_a_missing_build_directory() {
    let sandbox =
        Sandbox::admitted("test_no_build_directory").with_file("padding.knv", PADDING_TESTS);
    let test = sandbox.compiler_with_temporary_directory("missing", &["test", "padding.knv"]);
    assert!(
        test.assert_exit_code(2)
            .stderr()
            .starts_with("error: cannot create a build directory"),
        "{}",
        test.stderr()
    );
}

#[test]
fn test_reports_a_program_that_cannot_start() {
    let sandbox = Sandbox::admitted("test_missing_program")
        .with_file("padding.knv", PADDING_TESTS)
        .with_executable("tools/rustc", SILENT_RUSTC)
        .with_executable("tools/rustfmt", PASSTHROUGH_RUSTFMT);
    let test = sandbox.compiler_with_path("tools", &["test", "padding.knv"]);
    assert!(
        test.assert_exit_code(2)
            .stderr()
            .starts_with("error: cannot run"),
        "{}",
        test.stderr()
    );
}

#[test]
fn test_reports_a_directory_it_cannot_read() {
    let sandbox = Sandbox::admitted("test_unreadable_directory")
        .with_file("checks/hidden/stock.knv", "(defn restock () 1)\n");
    let hidden = sandbox.directory.join("checks/hidden");
    fs::set_permissions(&hidden, fs::Permissions::from_mode(Sandbox::NO_ACCESS))
        .expect("the sandbox changes permissions");
    let test = sandbox.compiler(&["test", "checks"]);
    fs::set_permissions(&hidden, fs::Permissions::from_mode(Sandbox::EXECUTABLE))
        .expect("the sandbox changes permissions");
    assert!(
        test.assert_exit_code(2)
            .stderr()
            .starts_with("error: cannot read `checks`"),
        "{}",
        test.stderr()
    );
}
