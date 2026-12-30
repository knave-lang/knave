use crate::eval::set_aside::evaluation::Evaluation;
use crate::support::snapshots::assert_snapshot;

const DENIED: &str = "(defproject demo (lints (unreachable-arm deny)))\n";
const WARNED: &str = "(defproject demo (lints (unreachable-arm warn)))\n";
const LINTED: &str =
    "(defn f (x)\n  (match x (_ 1) (_ 2)))\n(defn h (x)\n  (f x))\n(defn g (x)\n  (* x 2))\n";
const LINTED_AND_MISTYPED: &str =
    "(defn f (x)\n  (match 3 (_ 1) (_ 2))\n  (+ x \"one\"))\n(defn g (x)\n  (* x 2))\n";
const LINTED_BESIDE_A_MISTYPED: &str = "(defn f (x)\n  (+ x \"one\"))\n(defn h (x)\n  (f x)\n  (match 3 (_ 1) (_ 2)))\n(defn g (x)\n  (* x 2))\n";

struct Leveled;

impl Leveled {
    fn denying(name: &str, module: &str) -> Evaluation {
        Evaluation::of(name, module).with_file("project.knv", DENIED)
    }
}

#[test]
fn eval_reports_a_denied_lint_of_a_reached_form() {
    let evaluation = Leveled::denying("eval_denied_reached", LINTED);
    assert_eq!(evaluation.transcript("(h 1)"), evaluation.check());
}

#[test]
fn eval_sets_aside_a_form_that_holds_a_denied_lint() {
    let evaluation = Leveled::denying("eval_denied_unreached", LINTED);
    assert_snapshot!(evaluation.transcript("(g 1)"));
}

#[test]
fn eval_notes_a_denied_lint_beside_a_type_error_of_the_same_form() {
    let evaluation = Leveled::denying("eval_denied_mistyped", LINTED_AND_MISTYPED);
    assert_snapshot!(evaluation.transcript("(g 1)"));
}

#[test]
fn eval_notes_a_denied_lint_of_a_form_that_reaches_a_broken_one() {
    let evaluation = Leveled::denying("eval_denied_beside", LINTED_BESIDE_A_MISTYPED);
    assert_snapshot!(evaluation.transcript("(g 1)"));
}

#[test]
fn eval_reports_a_denied_lint_and_the_type_error_that_its_form_reaches() {
    let evaluation = Leveled::denying("eval_denied_both", LINTED_BESIDE_A_MISTYPED);
    assert_eq!(evaluation.transcript("(h 1)"), evaluation.check());
}

#[test]
fn eval_runs_a_form_that_holds_a_lint_at_level_warn() {
    let evaluation = Evaluation::of("eval_warned", LINTED).with_file("project.knv", WARNED);
    assert_snapshot!(evaluation.transcript("(h 1)"));
}
