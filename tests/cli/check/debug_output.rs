use crate::support::programs::MISTYPED_SUM;
use crate::support::sandbox::Sandbox;

const HELD_ACROSS_PUSH: &str =
    "(defn main ()\n  (local v (vec 1 2))\n  (local r (at v 0))\n  (push! v 4)\n  (println r))\n";
const LITERAL_NAMES: &str =
    "(defstruct user :name str)\n\n(defn main ()\n  (println (:name (->user :name \"Ana\"))))\n";

#[test]
fn check_printing_loans_lists_the_loans_live_at_each_change() {
    let sandbox = Sandbox::admitted("check_loans").with_file("held.knv", HELD_ACROSS_PUSH);
    let checked = sandbox.compiler(&["check", "--print-loans", "held.knv"]);
    assert_eq!(
        checked.assert_exit_code(0).stdout(),
        "main\n  3:16 borrow `v`: no live loan\n  4:10 change `v`: `v` lent at 3:16, held by `r`\n"
    );
}

#[test]
fn check_printing_loans_still_reports_a_type_error() {
    let sandbox = Sandbox::admitted("check_loans_mistyped").with_file("sum.knv", MISTYPED_SUM);
    let checked = sandbox.compiler(&["check", "--print-loans", "sum.knv"]);
    assert!(checked.assert_exit_code(1).stdout().is_empty());
}

#[test]
fn check_printing_text_lists_each_text_slot_decision() {
    let sandbox = Sandbox::admitted("check_text").with_file("names.knv", LITERAL_NAMES);
    let checked = sandbox.compiler(&["check", "--print-text", "names.knv"]);
    assert_eq!(
        checked.assert_exit_code(0).stdout(),
        "struct user\n  name: a 'static view, written a view\n"
    );
}

#[test]
fn check_printing_text_still_reports_a_type_error() {
    let sandbox = Sandbox::admitted("check_text_mistyped").with_file("sum.knv", MISTYPED_SUM);
    let checked = sandbox.compiler(&["check", "--print-text", "sum.knv"]);
    assert!(checked.assert_exit_code(1).stdout().is_empty());
}

#[test]
fn check_refuses_printing_text_and_loans_together() {
    let sandbox = Sandbox::admitted("check_text_and_loans").with_file("names.knv", LITERAL_NAMES);
    sandbox
        .compiler(&["check", "--print-text", "--print-loans", "names.knv"])
        .assert_exit_code(2);
}

#[test]
fn check_help_hides_the_flag_that_prints_text() {
    let help = Sandbox::admitted("check_help_hides_text").compiler(&["check", "--help"]);
    assert!(!help.assert_exit_code(0).stdout().contains("text"));
}

#[test]
fn check_help_hides_the_flag_that_prints_loans() {
    let help = Sandbox::admitted("check_help_hidden").compiler(&["check", "--help"]);
    assert!(!help.assert_exit_code(0).stdout().contains("loans"));
}
