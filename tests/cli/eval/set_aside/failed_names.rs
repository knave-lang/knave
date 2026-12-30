use crate::eval::set_aside::evaluation::Evaluation;
use crate::support::snapshots::assert_snapshot;

const UNRELATED: &str = "(defn g (x)\n  (* x 2))\n";
const LIBRARY: &str = "(export side)\n(def side 3)\n";

struct FailedName;

impl FailedName {
    fn called(name: &str, failing: &str, call: &str) -> Evaluation {
        let module = format!("{failing}\n(defn k ()\n  {call})\n{UNRELATED}");
        Evaluation::of(name, &module).with_file("sides.knv", LIBRARY)
    }

    fn of_a_missing_module(name: &str) -> Evaluation {
        Self::called(name, "(use nothere foo)", "(foo 1)")
    }

    fn of_a_missing_export(name: &str) -> Evaluation {
        Self::called(name, "(use sides nosuch side)", "(nosuch 1)")
    }

    fn of_a_struct(name: &str) -> Evaluation {
        Self::called(name, "(defstruct s :x)", "(->s :x 1)")
    }

    fn of_a_macro(name: &str) -> Evaluation {
        Self::called(name, "(defmacro m)", "(m 1)")
    }
}

#[test]
fn eval_reports_the_use_of_a_missing_module_whose_name_a_form_calls() {
    let evaluation = FailedName::of_a_missing_module("eval_missing_module_reached");
    assert_eq!(evaluation.transcript("(k)"), evaluation.check());
}

#[test]
fn eval_notes_the_use_of_a_missing_module_once_beside_a_call_of_its_name() {
    let evaluation = FailedName::of_a_missing_module("eval_missing_module_unreached");
    assert_snapshot!(evaluation.transcript("(g 1)"));
}

#[test]
fn eval_reports_the_use_of_a_missing_export_that_a_form_calls() {
    let evaluation = FailedName::of_a_missing_export("eval_missing_export_reached");
    assert_eq!(evaluation.transcript("(k)"), evaluation.check());
}

#[test]
fn eval_notes_the_use_of_a_missing_export_once_beside_a_call_of_it() {
    let evaluation = FailedName::of_a_missing_export("eval_missing_export_unreached");
    assert_snapshot!(evaluation.transcript("(g 1)"));
}

#[test]
fn eval_reports_a_struct_that_does_not_expand_whose_constructor_a_form_calls() {
    let evaluation = FailedName::of_a_struct("eval_failed_struct_reached");
    assert_eq!(evaluation.transcript("(k)"), evaluation.check());
}

#[test]
fn eval_notes_a_struct_that_does_not_expand_once_beside_a_call_of_its_constructor() {
    let evaluation = FailedName::of_a_struct("eval_failed_struct_unreached");
    assert_snapshot!(evaluation.transcript("(g 1)"));
}

#[test]
fn eval_reports_a_macro_that_does_not_expand_that_a_form_calls() {
    let evaluation = FailedName::of_a_macro("eval_failed_macro_reached");
    assert_eq!(evaluation.transcript("(k)"), evaluation.check());
}

#[test]
fn eval_notes_a_macro_that_does_not_expand_once_beside_a_call_of_it() {
    let evaluation = FailedName::of_a_macro("eval_failed_macro_unreached");
    assert_snapshot!(evaluation.transcript("(g 1)"));
}

#[test]
fn eval_reports_a_failed_use_whose_name_a_pattern_holds() {
    let evaluation = FailedName::called(
        "eval_failed_pattern",
        "(use nothere red)",
        "(match 2 (red 1))",
    );
    assert_eq!(evaluation.transcript("(k)"), evaluation.check());
}

#[test]
fn eval_runs_a_match_on_a_boolean_beside_a_failed_use() {
    let module = "(use nothere red)\n(defn h (x)\n  (match x (true 1) (false 2)))\n";
    let evaluation = Evaluation::of("eval_boolean_beside_failed", module);
    assert_snapshot!(evaluation.transcript("(h false)"));
}
