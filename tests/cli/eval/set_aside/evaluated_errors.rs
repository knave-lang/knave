use crate::eval::set_aside::evaluation::Evaluation;
use crate::support::snapshots::assert_snapshot;

const SHAPES: &str = "(export sized)\n(deftrait sized\n  (area (fn ((ref self)) int)))\n";
const LIBRARY: &str = "(use shapes sized)\n(export side)\n(def side 3)\n(impl sized int\n  (area (self) 70))\n(defn thing (x)\n  (+ x \"one\"))\n";
const MODULE: &str = "(use shapes sized)\n(use library side)\n(defn k ()\n  (area 5))\n";

struct EvaluatedError;

impl EvaluatedError {
    fn beside_a_lost_impl(name: &str) -> Evaluation {
        Evaluation::of(name, MODULE)
            .with_file("shapes.knv", SHAPES)
            .with_file("library.knv", LIBRARY)
    }
}

#[test]
fn an_evaluated_form_that_lost_an_impl_reports_the_library_too() {
    let evaluation = EvaluatedError::beside_a_lost_impl("eval_own_lost_impl");
    assert_snapshot!(evaluation.transcript("(area 5)"));
}

#[test]
fn an_evaluated_argument_that_lost_an_impl_reports_the_library_too() {
    let evaluation = EvaluatedError::beside_a_lost_impl("eval_own_lost_argument");
    assert_snapshot!(evaluation.transcript("(println (area 5))"));
}

#[test]
fn eval_json_gives_the_errors_of_a_lost_impl_the_level_error() {
    let evaluation = EvaluatedError::beside_a_lost_impl("eval_own_lost_json");
    assert_snapshot!(evaluation.json("(area 5)"));
}

#[test]
fn a_reached_definition_that_lost_an_impl_reports_the_library_too() {
    let evaluation = EvaluatedError::beside_a_lost_impl("eval_own_lost_definition");
    let refusal = evaluation.transcript("(k)");
    assert_eq!(refusal.matches("\nerror[L0404]").count(), 2, "{refusal}");
    assert!(!refusal.contains("set aside"), "{refusal}");
}

#[test]
fn an_evaluated_form_with_a_type_error_of_another_code_keeps_the_note_of_the_library() {
    let evaluation = EvaluatedError::beside_a_lost_impl("eval_own_untyped");
    assert_snapshot!(evaluation.transcript("none"));
}

#[test]
fn an_evaluated_form_with_an_ownership_error_keeps_the_note_of_the_library() {
    let evaluation = EvaluatedError::beside_a_lost_impl("eval_own_moved");
    let moved = "(local v (vec 1)) (local w v) (println (len v) (len w))";
    assert_snapshot!(evaluation.transcript(moved));
}
