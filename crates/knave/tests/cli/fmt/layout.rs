use knave::language::Language;

use super::{FORMATTED, UNFORMATTED, UNLAID_PROJECT};
use crate::support::programs::{BARE_ARROW_AND_TILDE_FENCE, UNCLOSED};
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

const BARE_ARROW_AND_TILDE_FENCE_LAID_OUT: &str = "(export pick)\n\n(defn pick (x)\n  \"Picks a number.\n\n  (pick   1)\n  =>\n\n  ~~~\n  (pick 2)\n  => 9\n  ~~~\"\n  x)\n";
const BARE_NAMES_PROJECT: &str = "(defproject demo alpha beta gamma delta epsilon zeta eta theta iota kappa lambda)\n\n(libraries alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu)\n\n(dependencies alpha beta gamma delta epsilon zeta eta theta iota kappa lambda)\n\n(dev-dependencies alpha beta gamma delta epsilon zeta eta theta iota kappa lambda)\n";

#[test]
fn fmt_rewrites_a_file_in_place_and_prints_nothing() {
    let sandbox = Sandbox::admitted("fmt_rewrites").with_file("twice.knv", UNFORMATTED);
    let formatted = sandbox.compiler(&["fmt", "twice.knv"]);
    formatted.assert_silent_success();
    assert_eq!(
        (formatted.stdout(), sandbox.contents("twice.knv")),
        (String::new(), FORMATTED.to_string())
    );
}

#[test]
fn fmt_check_prints_each_file_that_would_change_and_writes_nothing() {
    let sandbox = Sandbox::admitted("fmt_check_changes")
        .with_file("twice.knv", UNFORMATTED)
        .with_file("done.knv", FORMATTED);
    let check = sandbox.compiler(&["fmt", "--check", "twice.knv", "done.knv"]);
    check.assert_exit_code(1);
    assert_eq!(
        (check.stdout(), sandbox.contents("twice.knv")),
        ("twice.knv\n".to_string(), UNFORMATTED.to_string())
    );
}

#[test]
fn fmt_check_lists_a_file_whose_docstring_code_is_not_laid_out() {
    let sandbox = Sandbox::admitted("fmt_check_docstring_code").with_file(
        "twice.knv",
        "(defn twice (x)\n  \"Doubles.\n\n  (twice   3)\n  => 6\"\n  (* 2 x))\n",
    );
    let check = sandbox.compiler(&["fmt", "--check", "twice.knv"]);
    check.assert_exit_code(1);
    assert_eq!(check.stdout(), "twice.knv\n");
}

#[test]
fn fmt_check_warns_of_docstring_code_that_does_not_read_and_still_exits_0() {
    let sandbox = Sandbox::admitted("fmt_check_unreadable_docstring_code").with_file(
        "twice.knv",
        "(defn twice (x)\n  \"Doubles.\n\n  (twice   3\n  => 6\"\n  (* 2 x))\n",
    );
    let check = sandbox.compiler(&["fmt", "--check", "twice.knv"]);
    check.assert_exit_code(0);
    assert!(check.stderr().contains("warning[L0109]"));
}

#[test]
fn fmt_check_exits_0_when_every_file_is_formatted() {
    let sandbox = Sandbox::admitted("fmt_check_formatted").with_file("done.knv", FORMATTED);
    let check = sandbox.compiler(&["fmt", "--check", "done.knv"]);
    check.assert_silent_success();
    assert_eq!(check.stdout(), "");
}

#[test]
fn fmt_reads_standard_input_and_writes_the_formatted_text() {
    let sandbox = Sandbox::admitted("fmt_standard_input");
    let formatted = sandbox.compiler_reading(UNFORMATTED, &["fmt", "-"]);
    formatted.assert_silent_success();
    assert_eq!(formatted.stdout(), FORMATTED);
}

#[test]
fn fmt_check_of_standard_input_that_would_change_prints_its_name_and_exits_1() {
    let sandbox = Sandbox::admitted("fmt_check_standard_input_changes");
    let check = sandbox.compiler_reading(UNFORMATTED, &["fmt", "--check", "-"]);
    check.assert_exit_code(1);
    assert_eq!(check.stdout(), "<stdin>\n");
}

#[test]
fn fmt_check_of_formatted_standard_input_prints_nothing() {
    let sandbox = Sandbox::admitted("fmt_check_standard_input_formatted");
    let check = sandbox.compiler_reading(FORMATTED, &["fmt", "--check", "-"]);
    check.assert_silent_success();
    assert_eq!(check.stdout(), "");
}

#[test]
fn fmt_reports_a_reader_error_and_leaves_the_file_as_it_was() {
    let sandbox = Sandbox::admitted("fmt_reader_error")
        .with_file("unclosed.knv", UNCLOSED)
        .with_file("twice.knv", UNFORMATTED);
    let formatted = sandbox.compiler(&["fmt", "unclosed.knv", "twice.knv"]);
    formatted.assert_exit_code(1);
    assert!(
        formatted.stderr().contains("error[L0101]"),
        "{}",
        formatted.stderr()
    );
    assert_eq!(
        (
            sandbox.contents("unclosed.knv"),
            sandbox.contents("twice.knv")
        ),
        (UNCLOSED.to_string(), FORMATTED.to_string())
    );
}

#[test]
fn fmt_reads_a_bare_arrow_as_prose_and_a_tilde_block_as_a_fence() {
    let sandbox = Sandbox::admitted("fmt_bare_arrow_tilde_fence")
        .with_file("pick.knv", BARE_ARROW_AND_TILDE_FENCE);
    sandbox.compiler(&["fmt", "pick.knv"]).assert_exit_code(0);
    assert_eq!(
        sandbox.contents("pick.knv"),
        BARE_ARROW_AND_TILDE_FENCE_LAID_OUT
    );
}

#[test]
fn fmt_lays_out_the_project_file_by_its_shapes() {
    let sandbox =
        Sandbox::admitted("fmt_project").with_file(&Language::project_file_name(), UNLAID_PROJECT);
    let fmt = sandbox.compiler_reading(
        UNLAID_PROJECT,
        &["fmt", "-", "--stdin-path", &Language::project_file_name()],
    );
    assert_snapshot!(fmt.assert_silent_success().stdout());
}

#[test]
fn fmt_puts_each_bare_name_in_the_project_file_on_its_own_line() {
    let sandbox = Sandbox::admitted("fmt_project_names");
    let fmt = sandbox.compiler_reading(
        BARE_NAMES_PROJECT,
        &["fmt", "-", "--stdin-path", &Language::project_file_name()],
    );
    assert_snapshot!(fmt.assert_silent_success().stdout());
}
