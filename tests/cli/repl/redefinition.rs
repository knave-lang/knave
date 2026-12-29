use super::SHAPES_OF_TWO;
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

const PROMPT_REDEFINED_STRUCT: &str = "(defstruct user :name str)\n(def karl (->user :name \"karl\"))\n(defstruct user :name str :email str)\n(karl)\n";
const PROMPT_FAILED_REDEFINED_STRUCT: &str = "(defstruct user :name str)\n(def karl (->user :name \"karl\"))\n(defstruct user (name str))\n(:name karl)\n";
const PROMPT_CASCADE: &str = "(defstruct user :name str)\n(def karl (->user :name \"karl\"))\n(defn greet () (str \"hi \" (:name karl)))\n(defstruct user :name str :email str)\n(greet)\n";
const PROMPT_BROKEN_MACRO_CALLED: &str =
    "(defmacro bad () (template (missing-helper 1)))\n(+ 1 2)\n(defn f () (bad))\n(f)\n";
const PROMPT_BROKEN_MACRO_REDEFINED: &str = "(defmacro bad () (template 1))\n(defn f () (bad))\n(defmacro bad () (template (missing-helpr 1)))\n(f)\n";
const PROMPT_STOPS_BINDING: &str = "(defn pick (a b) a)\n(defmacro mk (a b) (template (defn (unquote (pick a b)) () 1)))\n(mk foo bar)\n(defn pick (a b) b)\n(foo)\n(bar)\n";
const PROMPT_TWO_BINDERS: &str = "(defn pick (a b) a)\n(defmacro mk (a b) (template (defn (unquote (pick a b)) () 1)))\n(mk foo bar)\n(defn bar () 2)\n(defn pick (a b) b)\n(bar)\n";
const PROMPT_WOULD_SET_ASIDE: &str = "(defstruct user :name str)\n(def karl (->user :name \"karl\"))\n(do (defstruct user :name str :email str) (defn show () (:name karl)))\n(:name karl)\n";
const PROMPT_RE_ENTERED_TYPE: &str = "(defstruct point :x i64 :y i64)\n(defn ->point (x y) (vec x y))\n(defstruct point :x i64 :y i64)\n(use geo area)\n";
const GEO_WITHOUT_POINT: &str = "(export area)\n(defn area (:p point) 1)\n";
const PROMPT_EXPRESSION_CALLING_A_BROKEN_MACRO: &str =
    "(defmacro bad () (template (missing-helper 1)))\n(bad)\n";
const PROMPT_TWO_ERRORS_IN_ONE_INPUT: &str = "(defstruct user :name str)\n(def karl (->user :name \"karl\"))\n(defn greet () (str (:name karl) (:name karl)))\n(defstruct user :name str :email str)\n";
const SHAPES_WITH_A_TYPO: &str =
    "(write-file \"shapes.knv\" \"(export circle)\\n(defn circle (r) (nope r))\\n\")\n";
const WRITE_FILE: &str = "(def write-file (rust \"std::fs::write({0}, {1}).unwrap()\" (fn ((ref str) (ref str)) unit)))\n";
const SHAPES_WITHOUT_SQUARE: &str =
    "(write-file \"shapes.knv\" \"(export circle)\\n(defn circle (r) r)\\n\")\n";
const PROMPT_LITERAL_OF_TWO_TYPES: &str = "(defn bar (x) (+ 1 2 3 x))\n(defn first () (println (bar 5)))\n(defn second () (println (bar 5.5)))\n(first)\n(second)\n";
const PROMPT_LITERAL_MISFIT: &str =
    "(defn add-big (x) (+ x 300))\n(defn caller () (println (add-big (the u8 5))))\n(add-big 5)\n";
const PROMPT_EDITED_LITERAL: &str = "(defn add-some (x) (+ x 3))\n(defn caller () (println (add-some (the u8 5))))\n(caller)\n(defn add-some (x) (+ x 300))\n(caller)\n";

struct RedefinitionSession;

impl RedefinitionSession {
    fn transcript(name: &str, input: &str) -> String {
        let sandbox = Sandbox::admitted(name).with_file("shapes.knv", SHAPES_OF_TWO);
        sandbox.compiler_reading(input, &["repl"]).transcript()
    }

    fn after_a_module_change(rest: &str) -> String {
        format!(
            "{WRITE_FILE}(use shapes circle square)\n(defn area () (square 2))\n{SHAPES_WITHOUT_SQUARE}{rest}"
        )
    }
}

#[test]
fn repl_sets_aside_an_input_that_a_redefinition_breaks() {
    assert_snapshot!(RedefinitionSession::transcript(
        "repl_redefined_struct",
        PROMPT_REDEFINED_STRUCT
    ));
}

#[test]
fn repl_rejects_a_failed_redefinition_and_keeps_the_old_definition() {
    assert_snapshot!(RedefinitionSession::transcript(
        "repl_failed_redefined_struct",
        PROMPT_FAILED_REDEFINED_STRUCT
    ));
}

#[test]
fn repl_sets_aside_the_inputs_that_a_set_aside_input_breaks() {
    assert_snapshot!(RedefinitionSession::transcript(
        "repl_cascade",
        PROMPT_CASCADE
    ));
}

#[test]
fn repl_rejects_a_call_to_a_broken_macro() {
    assert_snapshot!(RedefinitionSession::transcript(
        "repl_broken_macro_called",
        PROMPT_BROKEN_MACRO_CALLED
    ));
}

#[test]
fn repl_rejects_a_broken_macro_that_an_earlier_input_calls() {
    assert_snapshot!(RedefinitionSession::transcript(
        "repl_broken_macro_redefined",
        PROMPT_BROKEN_MACRO_REDEFINED
    ));
}

#[test]
fn repl_notes_a_name_that_an_input_stops_binding() {
    assert_snapshot!(RedefinitionSession::transcript(
        "repl_stops_binding",
        PROMPT_STOPS_BINDING
    ));
}

#[test]
fn repl_sets_aside_the_later_of_two_inputs_that_bind_one_name() {
    assert_snapshot!(RedefinitionSession::transcript(
        "repl_two_binders",
        PROMPT_TWO_BINDERS
    ));
}

#[test]
fn repl_notes_what_a_rejected_input_would_set_aside() {
    assert_snapshot!(RedefinitionSession::transcript(
        "repl_would_set_aside",
        PROMPT_WOULD_SET_ASIDE
    ));
}

#[test]
fn repl_sets_aside_the_inputs_of_a_module_changed_on_disk() {
    let input = RedefinitionSession::after_a_module_change("(defn z () 1)\n(area)\n");
    assert_snapshot!(RedefinitionSession::transcript(
        "repl_module_changed",
        &input
    ));
}

#[test]
fn repl_helps_an_expression_after_a_module_change() {
    let input = RedefinitionSession::after_a_module_change("(circle 2)\n");
    assert_snapshot!(RedefinitionSession::transcript(
        "repl_expression_after_module_change",
        &input
    ));
}

#[test]
fn repl_forgets_the_record_of_a_name_entered_again() {
    let sandbox = Sandbox::admitted("repl_re_entered_type").with_file("geo.knv", GEO_WITHOUT_POINT);
    let repl = sandbox.compiler_reading(PROMPT_RE_ENTERED_TYPE, &["repl"]);
    assert_snapshot!(repl.transcript());
}

#[test]
fn repl_gives_an_expression_calling_a_broken_macro_no_module_help() {
    assert_snapshot!(RedefinitionSession::transcript(
        "repl_expression_broken_macro",
        PROMPT_EXPRESSION_CALLING_A_BROKEN_MACRO
    ));
}

#[test]
fn repl_warns_once_for_an_input_with_two_errors() {
    assert_snapshot!(RedefinitionSession::transcript(
        "repl_two_errors_in_one_input",
        PROMPT_TWO_ERRORS_IN_ONE_INPUT
    ));
}

#[test]
fn repl_keeps_the_suggestion_of_a_module_typo_before_the_help_to_enter_again() {
    let input = format!("{WRITE_FILE}(use shapes circle)\n{SHAPES_WITH_A_TYPO}(defn z () 1)\n");
    assert_snapshot!(RedefinitionSession::transcript("repl_module_typo", &input));
}

#[test]
fn repl_helps_an_expression_whose_error_lies_in_a_changed_module() {
    let input = format!("{WRITE_FILE}(use shapes circle)\n{SHAPES_WITH_A_TYPO}(circle 2)\n");
    assert_snapshot!(RedefinitionSession::transcript(
        "repl_expression_module_typo",
        &input
    ));
}

#[test]
fn repl_takes_a_definition_that_brings_a_second_type_to_a_literal() {
    assert_snapshot!(RedefinitionSession::transcript(
        "repl_literal_of_two_types",
        PROMPT_LITERAL_OF_TWO_TYPES
    ));
}

#[test]
fn repl_rejects_a_definition_that_brings_a_type_a_literal_does_not_fit() {
    assert_snapshot!(RedefinitionSession::transcript(
        "repl_literal_misfit",
        PROMPT_LITERAL_MISFIT
    ));
}

#[test]
fn repl_sets_aside_a_caller_whose_type_an_edited_literal_does_not_fit() {
    assert_snapshot!(RedefinitionSession::transcript(
        "repl_edited_literal",
        PROMPT_EDITED_LITERAL
    ));
}
