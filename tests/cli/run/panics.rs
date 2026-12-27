use crate::support::panicking_program::PanickingProgram;
use crate::support::sandbox::Sandbox;

const FAILED_MAIN: &str = "(defn fails () (the (result i64 string) (err (str \"boom\"))))\n(defn main () (local value (try (fails))) (ok value))\n";
const REPORTING_MAIN: &str = "(defn works () (the (result i64 string) (ok 1)))\n(defn main ()\n  (eprintln \"working\")\n  (local value (try (works)))\n  (ok value))\n";
const ERROR_ONLY_MAIN: &str = "(defn main () (eprintln \"only\"))\n";
const UNWRAPPED_FAILURE: &str = "(defstruct failure :line i64)
(defn main ()
  (println (unwrap-ok (the (result i64 failure) (err (->failure 3))))))
";
const FAILING_ASSERT: &str = "(use prelude/test assert)\n\n(defn main ()\n  (assert (= (str \"a\") \"b\") \"they differ\"))\n";
const FAILED_ASSERT_TEXT: &str = "assertion failed at failing.knv:4:3: \
(assert (= (str \"a\") \"b\") \"they differ\")\nleft:  \"a\"\nright: \"b\"\nthey differ\n";

#[test]
fn a_failed_main_stops_without_a_panic_when_standard_error_is_a_dead_pipe() {
    let sandbox = Sandbox::admitted("dead_pipe_main_error").with_file("failure.knv", FAILED_MAIN);
    sandbox
        .compiler_with_a_closed_standard_error(&["run", "failure.knv"])
        .assert_no_panic();
}

#[test]
fn eprintln_in_a_result_main_stops_without_a_panic_when_standard_error_is_a_dead_pipe() {
    let sandbox = Sandbox::admitted("dead_pipe_eprintln").with_file("report.knv", REPORTING_MAIN);
    sandbox
        .compiler_with_a_closed_standard_error(&["run", "report.knv"])
        .assert_no_panic();
}

#[test]
fn eprintln_alone_stops_without_a_panic_when_standard_error_is_a_dead_pipe() {
    let sandbox =
        Sandbox::admitted("dead_pipe_error_only").with_file("report.knv", ERROR_ONLY_MAIN);
    sandbox
        .compiler_with_a_closed_standard_error(&["run", "report.knv"])
        .assert_no_panic();
}

#[test]
fn run_panics_with_the_printed_form_of_an_unwrapped_error() {
    let sandbox =
        Sandbox::admitted("unwrapped_failure").with_file("failure.knv", UNWRAPPED_FAILURE);
    let run = sandbox.compiler(&["run", "failure.knv"]);
    assert!(
        run.assert_exit_code(101)
            .stderr()
            .contains("called unwrap-ok on (err (->failure :line 3))")
    );
}

#[test]
fn a_panic_prints_its_source_location_and_no_backtrace_hint() {
    let program = PanickingProgram::new("panic_location");
    assert_eq!(
        program.stderr_without_backtrace_variable(),
        PanickingProgram::REPORT
    );
    assert_eq!(program.stderr_with_backtrace("0"), PanickingProgram::REPORT);
}

#[test]
fn a_panic_prints_the_backtrace_that_the_environment_asks_for() {
    let stderr = PanickingProgram::new("panic_backtrace").stderr_with_backtrace("1");
    let backtrace = stderr
        .strip_prefix(PanickingProgram::REPORT)
        .and_then(|rest| rest.strip_prefix(PanickingProgram::BACKTRACE_HEADER))
        .unwrap_or_else(|| panic!("{stderr}"));
    assert!(backtrace.contains("halves::main"), "{stderr}");
}

#[test]
fn a_panic_prints_its_source_location_when_rustfmt_writes_windows_line_ends() {
    let mut program = PanickingProgram::new("windows_line_ends");
    program.sandbox = program
        .sandbox
        .with_file("rustfmt.toml", "newline_style = \"Windows\"\n");
    assert_eq!(
        program.stderr_without_backtrace_variable(),
        PanickingProgram::REPORT
    );
}

#[test]
fn a_failed_assert_in_main_prints_its_location_and_both_sides() {
    let sandbox = Sandbox::admitted("assert_failed_run").with_file("failing.knv", FAILING_ASSERT);
    let run = sandbox.compiler(&["run", "failing.knv"]);
    assert!(
        run.assert_exit_code(101)
            .stderr()
            .contains(FAILED_ASSERT_TEXT),
        "{}",
        run.stderr()
    );
}
