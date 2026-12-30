use crate::eval::set_aside::evaluation::Evaluation;
use crate::support::snapshots::assert_snapshot;

const DENIED: &str = "(defproject demo (lints (unreachable-arm deny)))\n";
const WARNED: &str = "(defproject demo (lints (unreachable-arm warn)))\n";
const LINTED: &str = "(defn h (x)\n  (match x (_ 1) (_ 2)))\n";
const LINTED_BESIDE_A_MISTYPED: &str =
    "(defn h (x)\n  (match x (_ 1) (_ 2)))\n(defn f (x)\n  (+ x \"one\"))\n";
const LINTED_AND_MISTYPED: &str = "(defn h (x)\n  (match 3 (_ 1) (_ 2))\n  (+ x \"one\"))\n";
const LINTED_FORM: &str = "(match 3 (_ 1) (_ 2))";

struct Leveled;

impl Leveled {
    fn denying(name: &str, module: &str) -> Evaluation {
        Evaluation::of(name, module).with_file("project.knv", DENIED)
    }
}

#[test]
fn eval_runs_a_form_that_holds_a_denied_lint_and_prints_only_its_value() {
    let evaluation = Leveled::denying("eval_denied_lint", LINTED);
    assert_snapshot!(evaluation.transcript("(h 1)"));
}

#[test]
fn eval_notes_only_the_type_error_beside_a_denied_lint() {
    let evaluation = Leveled::denying("eval_denied_beside_error", LINTED_BESIDE_A_MISTYPED);
    assert_snapshot!(evaluation.transcript("(h 1)"));
}

#[test]
fn eval_reports_only_the_type_error_of_a_form_that_holds_a_denied_lint() {
    let evaluation = Leveled::denying("eval_denied_mistyped", LINTED_AND_MISTYPED);
    assert_snapshot!(evaluation.transcript("(h 1)"));
}

#[test]
fn eval_prints_no_denied_lint_of_an_evaluated_form() {
    let evaluation = Leveled::denying("eval_denied_evaluated", LINTED);
    assert_snapshot!(evaluation.transcript(LINTED_FORM));
}

#[test]
fn eval_prints_no_lint_at_level_warn() {
    let evaluation = Evaluation::of("eval_warned", LINTED).with_file("project.knv", WARNED);
    assert_snapshot!(evaluation.transcript("(h 1)"));
}

#[test]
fn eval_prints_no_lint_outside_a_project() {
    let evaluation = Evaluation::of("eval_unleveled", LINTED);
    assert_snapshot!(evaluation.transcript(LINTED_FORM));
}
