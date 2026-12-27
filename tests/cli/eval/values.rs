use serde_json::json;

use super::SESSION;
use crate::support::programs::ASSERTING_PROGRAM;
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

const TOP_LEVEL_DO_OF_EXPRESSIONS: &str = "(defn square (n) (* n n))\n(do (prn (square 3)))\n";

#[test]
fn eval_prints_a_value_as_prn_prints_it() {
    let sandbox = Sandbox::admitted("eval_value").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&["eval", "session.knv", "(->point (square 2) 3)"]);
    assert_eq!(
        eval.assert_silent_success().stdout(),
        "(->point :x 4 :y 3)\n"
    );
}

#[test]
fn eval_prints_through_the_prelude_prn_beside_a_module_prn() {
    let sandbox =
        Sandbox::admitted("eval_shadowed_prn").with_file("session.knv", "(defmacro prn (x) x)\n");
    let eval = sandbox.compiler(&["eval", "session.knv", "(str \"a\") 1"]);
    assert_eq!(eval.assert_silent_success().stdout(), "\"a\"\n1\n");
}

#[test]
fn eval_json_prints_through_the_prelude_pr_str_beside_a_module_pr_str() {
    let sandbox = Sandbox::admitted("eval_shadowed_pr_str")
        .with_file("session.knv", "(defn pr-str (x) (str \"mine\"))\n");
    let eval = sandbox.compiler(&["eval", "--json", "session.knv", "(fn () 1) 2"]);
    let replies = eval.assert_exit_code(0).json_replies();
    assert!(
        replies.contains(&json!({"value": "2", "form": 2})),
        "{replies:?}"
    );
}

#[test]
fn eval_prints_nothing_for_a_unit_result() {
    let sandbox = Sandbox::admitted("eval_unit").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&["eval", "session.knv", "(println \"side \" (square 3))"]);
    assert_eq!(eval.assert_silent_success().stdout(), "side 9\n");
}

#[test]
fn eval_runs_every_form_once_in_order_as_one_body() {
    let sandbox = Sandbox::admitted("eval_body").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&[
        "eval",
        "session.knv",
        "(local x 5) (println \"x\") (* x 2) (main)",
    ]);
    assert_eq!(
        eval.assert_silent_success().stdout(),
        "x\n10\nwritten main\n"
    );
}

#[test]
fn eval_notes_a_value_whose_type_does_not_implement_show() {
    let sandbox = Sandbox::admitted("eval_no_show").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&["eval", "session.knv", "(square 2) (fn ((x i64)) x)"]);
    assert_snapshot!(eval.assert_exit_code(0).stderr());
    assert_eq!(eval.stdout(), "4\n");
}

#[test]
fn eval_reports_an_open_type_on_the_form() {
    let sandbox = Sandbox::admitted("eval_open_type").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&["eval", "session.knv", "(println \"never\") none"]);
    assert_snapshot!(eval.assert_exit_code(1).stderr());
    assert_eq!(eval.stdout(), "");
}

#[test]
fn eval_wraps_a_lone_open_form() {
    let sandbox = Sandbox::admitted("eval_lone_open_form").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&["eval", "session.knv", "(vec)"]);
    assert_snapshot!(eval.assert_exit_code(1).stderr());
    assert_eq!(eval.stdout(), "");
}

#[test]
fn eval_wraps_the_innermost_open_value_of_a_form() {
    let sandbox = Sandbox::admitted("eval_inner_open_type").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&["eval", "session.knv", "(some none)"]);
    assert_snapshot!(eval.assert_exit_code(1).stderr());
    assert_eq!(eval.stdout(), "");
}

#[test]
fn eval_prints_a_borrowed_value() {
    let sandbox = Sandbox::admitted("eval_borrowed").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&["eval", "session.knv", "(as-str (str \"ab\"))"]);
    assert_eq!(eval.assert_silent_success().stdout(), "\"ab\"\n");
}

#[test]
fn eval_runs_a_top_level_do_of_expressions() {
    let sandbox = Sandbox::admitted("eval_do_of_expressions")
        .with_file("square.knv", TOP_LEVEL_DO_OF_EXPRESSIONS);
    let eval = sandbox.compiler(&[
        "eval",
        "--line",
        "2",
        "--column",
        "1",
        "square.knv",
        "(do (prn (square 3)))",
    ]);
    assert_eq!(eval.assert_silent_success().stdout(), "9\n");
}

#[test]
fn eval_prints_a_value_behind_a_mutable_borrow() {
    let sandbox = Sandbox::admitted("eval_mutable").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&["eval", "session.knv", "(local v (vec 1)) (mut v)"]);
    assert_eq!(eval.assert_silent_success().stdout(), "(vec 1)\n");
}

#[test]
fn assert_runs_under_eval() {
    let sandbox = Sandbox::admitted("assert_eval").with_file("shared.knv", ASSERTING_PROGRAM);
    let eval = sandbox.compiler(&["eval", "shared.knv", "(assert (= (positive 2) 2))"]);
    eval.assert_silent_success();
}
