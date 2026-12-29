use super::EVALUATED_GEOMETRY;
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

const GEOMETRY_DEFINITIONS: &str = "(defn area (w h) (* w h))\n(defn report ()\n  (println (area 4 5)))\n(do (defn twice (n) (* 2 n)))\n";
const MIXED_TOP_LEVEL_DO: &str =
    "(defn square (n) (* n n))\n(do (defn cube (n) (* n (square n))) (prn 7))\n";
const POINTS: &str = "(defstruct point :x i64 :y i64)\n";

#[test]
fn eval_runs_a_top_level_form_that_the_module_check_leaves_out() {
    let sandbox = Sandbox::admitted("eval_top_level").with_file("geometry.knv", EVALUATED_GEOMETRY);
    let eval = sandbox.compiler(&[
        "eval",
        "--line",
        "2",
        "--column",
        "1",
        "geometry.knv",
        "(area 2 3)",
    ]);
    assert_eq!(eval.assert_silent_success().stdout(), "6\n");
}

#[test]
fn eval_notes_a_definition_form_and_runs_nothing() {
    let sandbox =
        Sandbox::admitted("eval_definition").with_file("geometry.knv", GEOMETRY_DEFINITIONS);
    let eval = sandbox.compiler(&[
        "eval",
        "--line",
        "1",
        "--column",
        "1",
        "geometry.knv",
        "(defn area (w h) (* w h))",
    ]);
    assert_snapshot!(eval.assert_exit_code(0).stderr());
    assert_eq!(eval.stdout(), "");
}

#[test]
fn eval_notes_a_definition_inside_a_top_level_do() {
    let sandbox =
        Sandbox::admitted("eval_definition_in_do").with_file("geometry.knv", GEOMETRY_DEFINITIONS);
    let eval = sandbox.compiler(&[
        "eval",
        "--line",
        "4",
        "--column",
        "5",
        "geometry.knv",
        "(defn twice (n) (* 2 n))",
    ]);
    assert_snapshot!(eval.assert_exit_code(0).stderr());
}

#[test]
fn eval_runs_a_form_inside_a_definition() {
    let sandbox = Sandbox::admitted("eval_inside").with_file("geometry.knv", GEOMETRY_DEFINITIONS);
    let eval = sandbox.compiler(&[
        "eval",
        "--line",
        "3",
        "--column",
        "12",
        "geometry.knv",
        "(area 4 5)",
    ]);
    assert_eq!(eval.assert_silent_success().stdout(), "20\n");
}

#[test]
fn eval_notes_a_top_level_do_of_definitions() {
    let sandbox =
        Sandbox::admitted("eval_do_of_definitions").with_file("geometry.knv", GEOMETRY_DEFINITIONS);
    let eval = sandbox.compiler(&[
        "eval",
        "--line",
        "4",
        "--column",
        "1",
        "geometry.knv",
        "(do (defn twice (n) (* 2 n)))",
    ]);
    assert_snapshot!(eval.assert_exit_code(0).stderr());
}

#[test]
fn eval_reports_an_expression_beside_a_definition_in_a_top_level_do() {
    let sandbox = Sandbox::admitted("eval_mixed_do").with_file("mixed.knv", MIXED_TOP_LEVEL_DO);
    let eval = sandbox.compiler(&[
        "eval",
        "--line",
        "2",
        "--column",
        "1",
        "mixed.knv",
        "(do (defn cube (n) (* n (square n))) (prn 7))",
    ]);
    assert_snapshot!(eval.assert_exit_code(1).stderr());
    assert_eq!(eval.stdout(), "");
}

#[test]
fn eval_notes_a_struct_that_the_module_defines() {
    let sandbox = Sandbox::admitted("eval_struct_definition").with_file("points.knv", POINTS);
    let eval = sandbox.compiler(&[
        "eval",
        "--line",
        "1",
        "--column",
        "1",
        "points.knv",
        "(defstruct point :x i64 :y i64)",
    ]);
    assert_eq!(eval.assert_exit_code(0).stdout(), "");
}

struct EvaluatedDefinition;

impl EvaluatedDefinition {
    fn beside_a_failed_use(name: &str, definition: &str) -> String {
        let module = format!("(use shapse color)\n{definition}\n");
        let sandbox = Sandbox::admitted(name).with_file("session.knv", &module);
        let place = ["eval", "--line", "2", "--column", "1"];
        let arguments = [&place[..], &["session.knv", definition]].concat();
        sandbox.compiler(&arguments).assert_exit_code(1).stderr()
    }
}

#[test]
fn eval_reports_a_failed_use_whose_case_a_mistyped_definition_names() {
    let definition = "(defn k (c)\n  (match c (red 1) (blue \"two\")))";
    assert_snapshot!(EvaluatedDefinition::beside_a_failed_use(
        "eval_mistyped_definition",
        definition
    ));
}

#[test]
fn eval_reports_a_failed_use_whose_case_a_definition_names() {
    let definition = "(defn k (c)\n  (match c (red 1) (blue 2)))";
    assert_snapshot!(EvaluatedDefinition::beside_a_failed_use(
        "eval_matching_definition",
        definition
    ));
}

#[test]
fn eval_reports_the_type_error_of_an_evaluated_definition_beside_a_failed_use() {
    let definition = "(defn k (x)\n  (+ x \"one\"))";
    assert_snapshot!(EvaluatedDefinition::beside_a_failed_use(
        "eval_mistyped_beside_use",
        definition
    ));
}

#[test]
fn eval_notes_a_failed_use_beside_a_type_error_inside_the_match_of_a_definition() {
    let definition = "(defn k ()\n  (match (some 3) ((some n) (+ n \"one\")) (none 0)))";
    assert_snapshot!(EvaluatedDefinition::beside_a_failed_use(
        "eval_error_inside_definition",
        definition
    ));
}

#[test]
fn eval_notes_a_failed_use_beside_a_type_error_outside_the_match_of_a_definition() {
    let definition = "(defn k ()\n  (+ 1 \"one\")\n  (match (some 3) ((some n) n) (none 0)))";
    assert_snapshot!(EvaluatedDefinition::beside_a_failed_use(
        "eval_error_outside_definition",
        definition
    ));
}
