use serde_json::json;

use super::{EVALUATED_GEOMETRY, SESSION};
use crate::support::programs::{PAGE_PROGRAM, TWICE_PAGE};
use crate::support::sandbox::Sandbox;

const SCRATCH: &str = "(defn f (n) (* 2 n))\n\n(comment (f 1) (exit 3))\n";
const SHADOWED_PRINTLN: &str = "(defn println (x) x)\n(defn square (n) (* n n))\n";

#[test]
fn eval_json_streams_output_and_values_in_order() {
    let sandbox = Sandbox::admitted("eval_json_streams").with_file("session.knv", SESSION);
    let forms = "(do (print \"x\") 6) (println \"hi\") (square 3)";
    let eval = sandbox.compiler(&["eval", "--json", "session.knv", forms]);
    assert_eq!(
        eval.assert_silent_success().json_replies(),
        [
            json!({"out": "x"}),
            json!({"value": "6", "form": 1}),
            json!({"out": "hi\n"}),
            json!({"value": "9", "form": 3}),
            json!({"status": "done", "exit": 0}),
        ]
    );
}

#[test]
fn eval_json_echoes_the_id_on_every_object() {
    let sandbox = Sandbox::admitted("eval_json_id").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&[
        "eval",
        "--json",
        "--id",
        "7",
        "session.knv",
        "(println \"a\") (square 2)",
    ]);
    let replies = eval.assert_silent_success().json_replies();
    assert_eq!(replies.len(), 3);
    assert!(
        replies.iter().all(|reply| reply["id"] == "7"),
        "{replies:?}"
    );
}

#[test]
fn eval_json_numbers_a_value_by_its_form_among_definitions() {
    let sandbox =
        Sandbox::admitted("eval_json_numbers").with_file("geometry.knv", EVALUATED_GEOMETRY);
    let eval = sandbox.compiler(&[
        "eval",
        "--json",
        "--line",
        "1",
        "--column",
        "1",
        "geometry.knv",
        "(defn area (w h) (* w h))\n(area 2 3)",
    ]);
    let replies = eval.assert_exit_code(0).json_replies();
    assert_eq!(replies[1], json!({"value": "6", "form": 2}));
}

#[test]
fn eval_json_prints_nothing_for_a_comment_form() {
    let sandbox = Sandbox::admitted("eval_json_comment").with_file("scratch.knv", SCRATCH);
    let eval = sandbox.compiler(&[
        "eval",
        "--json",
        "--line",
        "3",
        "--column",
        "1",
        "scratch.knv",
        "(comment (f 1) (exit 3))",
    ]);
    assert_eq!(
        eval.assert_silent_success().json_replies(),
        [json!({"status": "done", "exit": 0})]
    );
}

#[test]
fn eval_json_runs_a_form_sent_from_inside_a_comment() {
    let sandbox = Sandbox::admitted("eval_json_inside_comment").with_file("scratch.knv", SCRATCH);
    let eval = sandbox.compiler(&[
        "eval",
        "--json",
        "--line",
        "3",
        "--column",
        "10",
        "scratch.knv",
        "(f 1)",
    ]);
    assert_eq!(
        eval.assert_silent_success().json_replies(),
        [
            json!({"value": "2", "form": 1}),
            json!({"status": "done", "exit": 0})
        ]
    );
}

#[test]
fn eval_json_prints_a_value_that_borrows_a_temporary() {
    let sandbox = Sandbox::admitted("eval_json_temporary").with_file("session.knv", SESSION);
    let forms = "(trim (as-str (str \" a\" \"b \")))";
    let eval = sandbox.compiler(&["eval", "--json", "session.knv", forms]);
    assert_eq!(
        eval.assert_silent_success().json_replies()[0],
        json!({"value": "\"ab\"", "form": 1})
    );
}

#[test]
fn eval_json_carries_an_inferred_type_as_a_string_value() {
    let sandbox = Sandbox::admitted("eval_json_infer").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&["eval", "--json", "session.knv", "(infer (vec 1 2))"]);
    assert_eq!(
        eval.assert_silent_success().json_replies()[0],
        json!({"value": "\"(vec int)\"", "form": 1})
    );
}

#[test]
fn eval_json_streams_a_doc_page_as_out() {
    let sandbox = Sandbox::admitted("eval_json_doc").with_file("page.knv", PAGE_PROGRAM);
    let eval = sandbox.compiler(&["eval", "--json", "page.knv", "(doc twice)"]);
    assert_eq!(
        eval.assert_silent_success().json_replies(),
        [
            json!({"out": TWICE_PAGE}),
            json!({"status": "done", "exit": 0})
        ]
    );
}

#[test]
fn eval_json_streams_standard_error_as_err() {
    let sandbox = Sandbox::admitted("eval_json_err").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&["eval", "--json", "session.knv", "(eprintln \"oops\")"]);
    assert_eq!(
        eval.assert_silent_success().json_replies(),
        [
            json!({"err": "oops\n"}),
            json!({"status": "done", "exit": 0})
        ]
    );
}

#[test]
fn eval_json_reports_a_note_as_a_diagnostic_without_a_code() {
    let sandbox = Sandbox::admitted("eval_json_note").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&["eval", "--json", "session.knv", "(fn ((x i64)) x)"]);
    let replies = eval.assert_silent_success().json_replies();
    let note = &replies[0]["diagnostics"][0];
    assert_eq!(note["severity"], "note");
    assert!(note.get("code").is_none(), "{note}");
    assert_eq!(
        (
            &note["file"],
            &note["line"],
            &note["column"],
            &note["end_column"]
        ),
        (&json!("<eval>"), &json!(1), &json!(1), &json!(17))
    );
    assert!(
        note["rendered"]
            .as_str()
            .is_some_and(|rendered| rendered.starts_with("note: the value has type"))
    );
    assert_eq!(replies[1], json!({"status": "done", "exit": 0}));
}

#[test]
fn eval_rejects_an_id_without_json() {
    let sandbox = Sandbox::admitted("eval_id_without_json").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&["eval", "--id", "7", "session.knv", "1"]);
    assert_eq!(eval.assert_exit_code(2).stdout(), "");
}

#[test]
fn eval_json_prints_a_value_beside_a_module_println() {
    let sandbox = Sandbox::admitted("eval_json_shadowed").with_file("square.knv", SHADOWED_PRINTLN);
    let eval = sandbox.compiler(&["eval", "--json", "square.knv", "(square 2)"]);
    assert_eq!(
        eval.assert_silent_success().json_replies()[0],
        json!({"value": "4", "form": 1})
    );
}

#[test]
fn eval_json_prints_values_of_two_types_in_one_call() {
    let sandbox = Sandbox::admitted("eval_json_two_types").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&[
        "eval",
        "--json",
        "session.knv",
        "(square 3) (->point :x 4 :y 3)",
    ]);
    assert_eq!(
        eval.assert_silent_success().json_replies(),
        [
            json!({"value": "9", "form": 1}),
            json!({"value": "(->point :x 4 :y 3)", "form": 2}),
            json!({"status": "done", "exit": 0}),
        ]
    );
}
