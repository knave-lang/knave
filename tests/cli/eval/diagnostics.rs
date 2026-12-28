use super::{EVALUATED_GEOMETRY, SESSION};
use crate::support::programs::{AREA_OF_A_STRING, UNREACHABLE_ARM};
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

const TOP_LEVEL_AREA_OF_A_STRING: &str = "(defn area (w h) (* w h))\n(area 2 \"3\")\n";
const UNREACHABLE_ARM_IN_A_BODY: &str =
    "(defn square (n) (* n n))\n(defn pick ()\n  (match 3 (_ 1) (_ 2)))\n";
const UNCLOSED_DEFINITION: &str = "(defn area (w h) (* w h)\n";
const DOCUMENTED_ONE: &str = "(use prelude/macros document)\n(defn f () 1)\n";

#[test]
fn eval_reports_a_reader_error_of_the_module_and_runs_nothing() {
    let sandbox =
        Sandbox::admitted("eval_module_error").with_file("geometry.knv", UNCLOSED_DEFINITION);
    let eval = sandbox.compiler(&["eval", "geometry.knv", "(println \"never\")"]);
    assert_snapshot!(eval.assert_exit_code(1).stderr());
    assert_eq!(eval.stdout(), "");
}

#[test]
fn eval_reports_a_recur_outside_a_function() {
    let sandbox = Sandbox::admitted("eval_recur_outside_function").with_file("empty.knv", "");
    let eval = sandbox.compiler(&["eval", "empty.knv", "(recur 1)"]);
    assert_snapshot!(eval.assert_exit_code(1).stderr());
}

#[test]
fn eval_reports_a_try_outside_a_function() {
    let sandbox = Sandbox::admitted("eval_try_outside_function").with_file("empty.knv", "");
    let eval = sandbox.compiler(&["eval", "empty.knv", "(try (ok 1))"]);
    assert_snapshot!(eval.assert_exit_code(1).stderr());
}

#[test]
fn eval_reports_a_diagnostic_of_a_form_at_its_own_line() {
    let sandbox =
        Sandbox::admitted("eval_form_error").with_file("geometry.knv", TOP_LEVEL_AREA_OF_A_STRING);
    let eval = sandbox.compiler(&[
        "eval",
        "--line",
        "2",
        "--column",
        "1",
        "geometry.knv",
        "(area 2 \"3\")",
    ]);
    assert_snapshot!(eval.assert_exit_code(1).stderr());
}

#[test]
fn eval_reports_a_diagnostic_inside_a_definition_once() {
    let sandbox = Sandbox::admitted("eval_form_in_definition_error")
        .with_file("geometry.knv", AREA_OF_A_STRING);
    let eval = sandbox.compiler(&[
        "eval",
        "--line",
        "2",
        "--column",
        "17",
        "geometry.knv",
        "(area 2 \"3\")",
    ]);
    assert_snapshot!(eval.assert_exit_code(1).stderr());
}

#[test]
fn eval_rejects_forms_that_are_not_the_text_at_their_position() {
    let sandbox = Sandbox::admitted("eval_misplaced").with_file("geometry.knv", EVALUATED_GEOMETRY);
    let eval = sandbox.compiler(&[
        "eval",
        "--line",
        "2",
        "--column",
        "2",
        "geometry.knv",
        "(area 2 3)",
    ]);
    assert_eq!(
        eval.assert_exit_code(2).stderr(),
        "error: the forms are not the text of `geometry.knv` at 2:2\n"
    );
}

#[test]
fn eval_rejects_a_line_without_a_column() {
    let sandbox = Sandbox::admitted("eval_line_only").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&["eval", "--line", "2", "session.knv", "1"]);
    assert!(
        eval.assert_exit_code(2)
            .stderr()
            .contains("--column <COLUMN>")
    );
}

#[test]
fn eval_prints_a_warning_of_the_module_once_beside_a_warning_of_a_form() {
    let sandbox = Sandbox::admitted("eval_warnings").with_file("pick.knv", UNREACHABLE_ARM);
    let eval = sandbox.compiler(&["eval", "pick.knv", "(match 3 (_ 1) (_ 2))"]);
    let stderr = eval.assert_exit_code(0).stderr();
    assert_eq!(stderr.matches("--> pick.knv").count(), 1, "{stderr}");
    assert_eq!(stderr.matches("--> <eval>").count(), 1, "{stderr}");
    assert_eq!(eval.stdout(), "1\n");
}

#[test]
fn eval_prints_a_warning_of_the_module_once_beside_a_failing_form() {
    let sandbox = Sandbox::admitted("eval_warning_beside_error")
        .with_file("pick.knv", UNREACHABLE_ARM_IN_A_BODY);
    let eval = sandbox.compiler(&["eval", "pick.knv", "(square \"a\")"]);
    let stderr = eval.assert_exit_code(1).stderr();
    assert_eq!(
        stderr.matches("unreachable `match` arm").count(),
        1,
        "{stderr}"
    );
}

#[test]
fn eval_prints_a_warning_of_a_form_inside_a_definition_once() {
    let sandbox =
        Sandbox::admitted("eval_warning_inside").with_file("pick.knv", UNREACHABLE_ARM_IN_A_BODY);
    let eval = sandbox.compiler(&[
        "eval",
        "--line",
        "3",
        "--column",
        "3",
        "pick.knv",
        "(match 3 (_ 1) (_ 2))",
    ]);
    let stderr = eval.assert_exit_code(0).stderr();
    assert_eq!(
        stderr.matches("unreachable `match` arm").count(),
        1,
        "{stderr}"
    );
    assert_eq!(eval.stdout(), "1\n");
}

#[test]
fn eval_prints_a_warning_of_a_form_at_the_range_of_a_module_warning() {
    let sandbox =
        Sandbox::admitted("eval_warning_same_range").with_file("pick.knv", UNREACHABLE_ARM);
    let indented = format!("{}(match 3 (_ 1) (_ 2))", " ".repeat(15));
    let eval = sandbox.compiler(&["eval", "pick.knv", &indented]);
    let stderr = eval.assert_exit_code(0).stderr();
    assert_eq!(stderr.matches("--> pick.knv").count(), 1, "{stderr}");
    assert_eq!(stderr.matches("--> <eval>").count(), 1, "{stderr}");
}

#[test]
fn eval_reports_a_document_of_a_name_the_module_does_not_define() {
    let sandbox =
        Sandbox::admitted("eval_undefined_documented_term").with_file("e.knv", DOCUMENTED_ONE);
    let eval = sandbox.compiler(&["eval", "e.knv", "(document (nope) \"Says nothing.\") (f)"]);
    assert_snapshot!(eval.assert_exit_code(1).stderr());
    assert_eq!(eval.stdout(), "");
}

#[test]
fn eval_reports_a_misplaced_documented_definition_once() {
    let sandbox = Sandbox::admitted("eval_misplaced_documented_definition")
        .with_file("e.knv", DOCUMENTED_ONE);
    let eval = sandbox.compiler(&["eval", "e.knv", "(defn k () \"K doc.\" 2) (doc k)"]);
    let stderr = eval.assert_exit_code(1).stderr();
    assert_eq!(stderr.matches("error[L0208]").count(), 1, "{stderr}");
    assert!(!stderr.contains("L0351"), "{stderr}");
}

#[test]
fn eval_reports_a_macro_that_passes_the_step_limit() {
    let sandbox = Sandbox::admitted("eval_step_limit")
        .with_file("session.knv", "(defmacro spin () ((fn () (recur))))\n");
    let eval = sandbox.compiler(&["eval", "session.knv", "(with-macro-steps 1000 (spin))"]);
    assert_snapshot!(eval.transcript());
}

#[test]
fn form_location_keeps_the_name_of_a_source_outside_the_root() {
    let sandbox = Sandbox::admitted("form_location_outside_root").with_file(
        "library/located.knv",
        "(use code form-location)\n\n(def here (macro (form) (form-location form)))\n",
    );
    let eval = sandbox.compiler(&["eval", "library/located.knv", "(println (here))"]);
    assert_eq!(eval.assert_silent_success().stdout(), "<eval>:1:10\n");
}
