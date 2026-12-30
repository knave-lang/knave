use serde_json::json;

use super::{EVALUATED_GEOMETRY, EXITS, SESSION};
use crate::support::fake_tools::{PASSTHROUGH_RUSTFMT, SILENT_RUSTC};
use crate::support::outcome::Outcome;
use crate::support::programs::{AREA_OF_A_STRING, SECOND_TRAIT_PATH};
use crate::support::sandbox::Sandbox;

const COUNT_THEN_FAIL: &str = "(def exit (rust \"std::process::exit({0})\" (fn (i32) unit)))\n(type count-up (fn (i64) unit))\n(defn count-up (i)\n  (println i)\n  (if (< i 1000000) (recur (+ i 1)) (exit 7)))\n";

#[test]
fn eval_json_places_an_error_in_the_module_text_in_bytes() {
    let sandbox = Sandbox::admitted("eval_json_error").with_file(
        "geometry.knv",
        "(defn area (w h) (* w h))\n(do \"☃\" (area 2 \"3\"))\n",
    );
    let eval = sandbox.compiler(&[
        "eval",
        "--json",
        "--line",
        "2",
        "--column",
        "1",
        "geometry.knv",
        "(do \"☃\" (area 2 \"3\"))",
    ]);
    let replies = eval.assert_exit_code(1).json_replies();
    let error = &replies[0]["diagnostics"][0];
    assert_eq!(
        (&error["severity"], &error["code"], &error["file"]),
        (&json!("error"), &json!("L0401"), &json!("geometry.knv"))
    );
    assert_eq!(
        (
            &error["line"],
            &error["column"],
            &error["end_line"],
            &error["end_column"]
        ),
        (&json!(2), &json!(19), &json!(2), &json!(22))
    );
    assert!(eval.stdout().starts_with(
        r#"{"diagnostics":[{"severity":"error","code":"L0401","message":"mismatched types","file":"geometry.knv","line":2,"column":19,"end_line":2,"end_column":22,"rendered":"#
    ));
    assert_eq!(replies[1], json!({"status": "done", "exit": 1}));
}

#[test]
fn eval_json_reports_a_diagnostic_of_the_module_and_runs_nothing() {
    let sandbox =
        Sandbox::admitted("eval_json_module_error").with_file("geometry.knv", AREA_OF_A_STRING);
    let eval = sandbox.compiler(&["eval", "--json", "geometry.knv", "(println \"never\")"]);
    let replies = eval.assert_exit_code(1).json_replies();
    assert_eq!(replies.len(), 2, "{replies:?}");
    assert_eq!(replies[0]["diagnostics"][0]["code"], "L0401");
    assert_eq!(replies[1], json!({"status": "done", "exit": 1}));
    assert_eq!(eval.stderr(), "");
}

#[test]
fn eval_json_ends_with_the_exit_code_of_the_program() {
    let sandbox = Sandbox::admitted("eval_json_exit").with_file("exits.knv", EXITS);
    let eval = sandbox.compiler(&["eval", "--json", "exits.knv", "(exit 3)"]);
    assert_eq!(
        eval.assert_exit_code(3).json_replies(),
        [json!({"status": "done", "exit": 3})]
    );
}

#[test]
fn eval_json_ends_with_128_plus_the_signal_then_dies_by_it() {
    let sandbox = Sandbox::admitted("eval_json_signal").with_file("exits.knv", EXITS);
    let eval = sandbox.compiler(&["eval", "--json", "exits.knv", "(abort)"]);
    assert_eq!(
        eval.assert_killed_by(Outcome::SIGABRT).json_replies(),
        [json!({"status": "done", "exit": 134})]
    );
}

#[test]
fn eval_json_dies_by_sigpipe_when_its_output_closes() {
    let sandbox = Sandbox::admitted("eval_json_closed_output").with_file("session.knv", SESSION);
    let forms = "(for-each (range 0 1000000) (fn (i) (println i)))";
    sandbox
        .compiler_writing_to_a_closed_pipe(&["eval", "--json", "session.knv", forms])
        .assert_killed_by(Outcome::SIGPIPE);
}

#[test]
fn eval_json_writes_no_json_for_misplaced_forms() {
    let sandbox =
        Sandbox::admitted("eval_json_misplaced").with_file("geometry.knv", EVALUATED_GEOMETRY);
    let eval = sandbox.compiler(&[
        "eval",
        "--json",
        "--line",
        "9",
        "--column",
        "1",
        "geometry.knv",
        "(area 2 3)",
    ]);
    assert_eq!(eval.assert_exit_code(2).stdout(), "");
    assert!(
        eval.stderr()
            .starts_with("error: the forms are not the text")
    );
}

#[test]
fn eval_json_writes_no_json_for_a_missing_module() {
    let sandbox = Sandbox::admitted("eval_json_missing");
    let eval = sandbox.compiler(&["eval", "--json", "missing.knv", "1"]);
    assert_eq!(eval.assert_exit_code(2).stdout(), "");
    assert!(
        eval.stderr()
            .starts_with("error: cannot read `missing.knv`")
    );
}

#[test]
fn eval_json_reports_a_warning_with_its_severity_and_code() {
    let sandbox = Sandbox::admitted("eval_json_warning").with_file("shows.knv", SECOND_TRAIT_PATH);
    let eval = sandbox.compiler(&["eval", "--json", "shows.knv", "(do)"]);
    let replies = eval.assert_silent_success().json_replies();
    let warning = &replies[0]["diagnostics"][0];
    assert_eq!(warning["severity"], "warning");
    assert!(warning["code"].is_string(), "{warning}");
}

#[test]
fn eval_json_stops_a_program_whose_output_closes() {
    let sandbox =
        Sandbox::admitted("eval_json_closed_count").with_file("count.knv", COUNT_THEN_FAIL);
    sandbox
        .compiler_writing_to_a_closed_pipe(&["eval", "--json", "count.knv", "(count-up 0)"])
        .assert_killed_by(Outcome::SIGPIPE);
}

#[test]
fn eval_json_ends_with_status_2_for_a_program_that_cannot_start() {
    let sandbox = Sandbox::admitted("eval_json_missing_program")
        .with_file("session.knv", SESSION)
        .with_executable("tools/rustc", SILENT_RUSTC)
        .with_executable("tools/rustfmt", PASSTHROUGH_RUSTFMT);
    let eval = sandbox.compiler_with_path("tools", &["eval", "--json", "session.knv", "1"]);
    assert_eq!(
        eval.assert_exit_code(2).json_replies(),
        [json!({"status": "done", "exit": 2})]
    );
    assert!(eval.stderr().starts_with("error: cannot run"));
}

#[test]
fn eval_json_ends_with_status_2_without_rustc() {
    let sandbox = Sandbox::admitted("eval_json_missing_rustc")
        .with_file("shows.knv", SECOND_TRAIT_PATH)
        .with_executable("tools/rustfmt", PASSTHROUGH_RUSTFMT);
    let eval = sandbox.compiler_with_path("tools", &["eval", "--json", "shows.knv", "1"]);
    let replies = eval.assert_exit_code(2).json_replies();
    assert_eq!(replies[0]["diagnostics"][0]["severity"], "warning");
    assert_eq!(replies[1], json!({"status": "done", "exit": 2}));
}

#[test]
fn eval_json_ends_with_status_2_without_a_build_directory() {
    let sandbox = Sandbox::admitted("eval_json_no_temporary").with_file("session.knv", SESSION);
    let eval = sandbox
        .compiler_with_temporary_directory("missing", &["eval", "--json", "session.knv", "1"]);
    assert_eq!(
        eval.assert_exit_code(2).json_replies(),
        [json!({"status": "done", "exit": 2})]
    );
    assert!(
        eval.stderr()
            .starts_with("error: cannot create a build directory")
    );
}

#[test]
fn eval_json_reports_a_reader_error_in_the_forms() {
    let sandbox = Sandbox::admitted("eval_json_reader_error").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&["eval", "--json", "session.knv", "(square 2"]);
    let replies = eval.assert_exit_code(1).json_replies();
    assert_eq!(replies[0]["diagnostics"][0]["code"], "L0101");
    assert_eq!(replies[1], json!({"status": "done", "exit": 1}));
    assert_eq!(eval.stderr(), "");
}
