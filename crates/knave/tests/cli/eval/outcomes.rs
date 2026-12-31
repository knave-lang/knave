use knave::build::EmittedFormatting;

use super::{EXITS, SESSION};
use crate::support::outcome::Outcome;
use crate::support::programs::ASSERTING_PROGRAM;
use crate::support::sandbox::Sandbox;

#[test]
fn eval_exits_with_the_program_exit_code() {
    let sandbox = Sandbox::admitted("eval_exit").with_file("exits.knv", EXITS);
    sandbox
        .compiler(&["eval", "exits.knv", "(exit 3)"])
        .assert_exit_code(3);
}

#[test]
fn eval_exits_with_the_code_of_a_panic() {
    let sandbox = Sandbox::admitted("eval_panic").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&["eval", "session.knv", "(at (vec 1) 5)"]);
    assert!(
        eval.assert_exit_code(101)
            .stderr()
            .contains("index out of bounds")
    );
}

#[test]
fn eval_dies_by_the_signal_that_kills_the_program() {
    let sandbox = Sandbox::admitted("eval_signal").with_file("exits.knv", EXITS);
    sandbox
        .compiler(&["eval", "exits.knv", "(abort)"])
        .assert_killed_by(Outcome::SIGABRT);
}

#[test]
fn eval_dies_by_sigpipe_when_its_output_closes() {
    let sandbox = Sandbox::admitted("eval_closed_output").with_file("session.knv", SESSION);
    let forms = "(for-each (range 0 1000000) (fn (i) (println i)))";
    sandbox
        .compiler_writing_to_a_closed_pipe(&["eval", "session.knv", forms])
        .assert_killed_by(Outcome::SIGPIPE);
}

#[test]
fn eval_leaves_no_build_directory_beside_the_module() {
    let sandbox = Sandbox::admitted("eval_no_target").with_file("session.knv", SESSION);
    sandbox
        .compiler(&["eval", "session.knv", "(square 2)"])
        .assert_exit_code(0);
    assert!(!sandbox.directory.join("target").exists());
}

#[test]
fn eval_rejects_a_malformed_rustfmt_time_limit_as_a_usage_error() {
    let sandbox =
        Sandbox::admitted("eval_malformed_rustfmt_time_limit").with_file("session.knv", SESSION);
    let eval =
        sandbox.compiler_with_rustfmt_time_limit_value("soon", &["eval", "session.knv", "(* 2 3)"]);
    let stderr = eval.assert_exit_code(2).stderr();
    assert!(
        stderr.contains(&EmittedFormatting::time_limit_variable()),
        "{stderr}"
    );
}

#[test]
fn eval_reports_unreadable_input() {
    let sandbox = Sandbox::admitted("eval_unreadable_input");
    let eval = sandbox.compiler_reading(b"\xff", &["eval", "--stdin", "buffer.knv", "1"]);
    assert_eq!(eval.assert_exit_code(2).stdout(), "");
    assert_eq!(
        eval.stderr(),
        "error: cannot read standard input: stream did not contain valid UTF-8\n"
    );
}

#[test]
fn a_failed_assert_under_eval_prints_both_sides() {
    let sandbox =
        Sandbox::admitted("assert_eval_failed").with_file("shared.knv", ASSERTING_PROGRAM);
    let eval = sandbox.compiler(&["eval", "shared.knv", "(assert (= (positive 2) 3))"]);
    assert!(
        eval.assert_exit_code(101).stderr().contains(
            "assertion failed at <eval>:1:1: (assert (= (positive 2) 3))\nleft:  2\nright: 3\n"
        ),
        "{}",
        eval.stderr()
    );
}
