use super::SHAPES_OF_TWO;
use crate::support::programs::PROMPT_DEFINITIONS;
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

const PROMPT_RUNAWAY_MACRO: &str =
    "(defmacro spin () ((fn () (recur))))\n(with-macro-steps 1000 (spin))\n(+ 1 2)\n";
const PROMPT_INFER: &str = "(defn identity (x) x)\n(infer (vec 1 2))\n(infer identity)\n(infer none)\n(infer 1.5)\n(def text (infer identity))\ntext\n";
const PROMPT_PRELUDE_REDEFINITION: &str =
    "(not true)\n(defn not (value) value)\n(not true)\n(defn not (value) false)\n(not true)\n";
const PROMPT_REDEFINITION: &str = "(defn square (n) (* n n))\n(defn cube (n) (* n (square n)))\n(cube 3)\n(defn square (n) (+ n n))\n(cube 3)\n";
const PROMPT_DROPPING_REPLACEMENT: &str = "(defstruct point :x i64 :y i64)
(defn ->point (x y) (vec x y))
(->point 1 2)
";
const PROMPT_REPLACEMENT_OF_TWO: &str = "(defn circle (r) r)\n(defn square (s) s)\n(do (defn circle (r) (+ r 1)) (defn square (s) (+ s 2)))\n(+ (circle 1) (square 1))\n";
const PROMPT_FAILING_DEFINITION: &str =
    "(defn twice (x) (* 2 x))\n(defn twice (x) (+ x \"a\"))\n(twice 4)\n";
const PROMPT_FORMS_ON_ONE_LINE: &str = "(defn twice (x) (* 2 x)) (twice 4) (twice 5)\n";
const PROMPT_MULTI_LINE: &str =
    "(defn greet (name)\n  (println \"hello, \"\n    name))\n(greet \"line\nbreak\")\n";
const PROMPT_USES: &str =
    "(use shapes circle square)\n(circle 2)\n(use shapes circle)\n(square 3)\n";
const PROMPT_PANIC: &str = "(defn twice (x) (* 2 x))\n(at (vec 1 2) 5)\n(twice 4)\n";
const PROMPT_ABORT: &str =
    "(def abort (rust \"std::process::abort()\" (fn () unit)))\n(abort)\n(+ 1 2)\n";
const PROMPT_EXIT: &str =
    "(def exit (rust \"std::process::exit({0})\" (fn (i32) unit)))\n(exit 3)\n(exit 0)\n";
const PROMPT_UNCLOSED_END: &str = "(+ 1 2)\n(defn twice (x)\n  (* 2 x)\n";
const PROMPT_NOT_UTF8: &[u8] = b"(+ 1 1)\n\xff\n";
const PROMPT_EXTRA_CLOSE: &str = "(+ 1 2))\n(+ 3 4)\n(+ 3 \"a\")\n";
const PROMPT_ENUM_REDEFINITION: &str = "(defenum shape circle square)\n(defenum shape circle square triangle)\n(match shape/triangle (triangle 3) (_ 0))\n";
const PROMPT_WARNING: &str = "(defn pick (x) (match x (_ 1) (_ 2)))\n(pick 1)\n(defn other () 1)\n(defn another () 2)\n(pick 2)\n";

#[test]
fn repl_keeps_definitions_and_prints_expressions() {
    let sandbox = Sandbox::admitted("repl_definitions");
    let repl = sandbox.compiler_reading(PROMPT_DEFINITIONS, &["repl"]);
    assert_snapshot!(repl.transcript());
}

#[test]
fn repl_keeps_its_session_after_a_macro_passes_the_step_limit() {
    let sandbox = Sandbox::admitted("repl_step_limit");
    let repl = sandbox.compiler_reading(PROMPT_RUNAWAY_MACRO, &["repl"]);
    assert_snapshot!(repl.transcript());
}

#[test]
fn repl_prints_an_inferred_type_as_a_string() {
    let sandbox = Sandbox::admitted("repl_infer");
    let repl = sandbox.compiler_reading(PROMPT_INFER, &["repl"]);
    assert_snapshot!(repl.transcript());
}

#[test]
fn repl_shadows_a_prelude_name_and_replaces_its_own_definition_of_it() {
    let sandbox = Sandbox::admitted("repl_prelude_redefinition");
    let repl = sandbox.compiler_reading(PROMPT_PRELUDE_REDEFINITION, &["repl"]);
    assert_snapshot!(repl.transcript());
}

#[test]
fn repl_replaces_an_earlier_definition_of_the_same_name() {
    let sandbox = Sandbox::admitted("repl_redefinition");
    let repl = sandbox.compiler_reading(PROMPT_REDEFINITION, &["repl"]);
    assert_snapshot!(repl.transcript());
}

#[test]
fn repl_sets_aside_a_name_that_a_replacement_drops() {
    let sandbox = Sandbox::admitted("repl_dropping_replacement");
    let repl = sandbox.compiler_reading(PROMPT_DROPPING_REPLACEMENT, &["repl"]);
    assert_snapshot!(repl.transcript());
}

#[test]
fn repl_replaces_every_earlier_input_that_shares_a_name() {
    let sandbox = Sandbox::admitted("repl_replacement_of_two");
    let repl = sandbox.compiler_reading(PROMPT_REPLACEMENT_OF_TWO, &["repl"]);
    assert_snapshot!(repl.transcript());
}

#[test]
fn repl_rejects_a_failing_definition_and_keeps_the_buffer() {
    let sandbox = Sandbox::admitted("repl_failing_definition");
    let repl = sandbox.compiler_reading(PROMPT_FAILING_DEFINITION, &["repl"]);
    assert_snapshot!(repl.transcript());
}

#[test]
fn repl_enters_each_form_of_a_line_as_its_own_input() {
    let sandbox = Sandbox::admitted("repl_forms_on_one_line");
    let repl = sandbox.compiler_reading(PROMPT_FORMS_ON_ONE_LINE, &["repl"]);
    assert_snapshot!(repl.transcript());
}

#[test]
fn repl_reads_an_unclosed_list_or_string_across_lines() {
    let sandbox = Sandbox::admitted("repl_multi_line");
    let repl = sandbox.compiler_reading(PROMPT_MULTI_LINE, &["repl"]);
    assert_snapshot!(repl.transcript());
}

#[test]
fn repl_ends_an_input_at_an_extra_close() {
    let sandbox = Sandbox::admitted("repl_extra_close");
    let repl = sandbox.compiler_reading(PROMPT_EXTRA_CLOSE, &["repl"]);
    assert_snapshot!(repl.transcript());
}

#[test]
fn repl_resolves_use_from_the_root_and_sets_aside_an_import_it_drops() {
    let sandbox = Sandbox::admitted("repl_uses").with_file("lib/shapes.knv", SHAPES_OF_TWO);
    let repl = sandbox.compiler_reading(PROMPT_USES, &["repl", "--root", "lib"]);
    assert_snapshot!(repl.transcript());
}

#[test]
fn repl_shows_a_panic_and_keeps_its_definitions() {
    let sandbox = Sandbox::admitted("repl_panic");
    let repl = sandbox.compiler_reading(PROMPT_PANIC, &["repl"]);
    let stderr = repl.assert_exit_code(0).stderr();
    assert!(stderr.contains("index out of bounds"), "{stderr}");
    assert!(
        stderr.ends_with("note: the program exited with code 101\n"),
        "{stderr}"
    );
    assert_eq!(repl.stdout(), "8\n");
}

#[test]
fn repl_notes_128_plus_the_signal_that_kills_a_program_and_keeps_going() {
    let sandbox = Sandbox::admitted("repl_abort");
    let repl = sandbox.compiler_reading(PROMPT_ABORT, &["repl"]);
    let stderr = repl.assert_exit_code(0).stderr();
    assert!(
        stderr.contains("note: the program exited with code 134\n"),
        "{stderr}"
    );
    assert_eq!(repl.stdout(), "3\n");
}

#[test]
fn repl_notes_a_nonzero_exit_of_a_program() {
    let sandbox = Sandbox::admitted("repl_exit");
    let repl = sandbox.compiler_reading(PROMPT_EXIT, &["repl"]);
    assert_snapshot!(repl.transcript());
}

#[test]
fn repl_reports_the_end_of_input_inside_a_list_and_quits() {
    let sandbox = Sandbox::admitted("repl_unclosed_end");
    let repl = sandbox.compiler_reading(PROMPT_UNCLOSED_END, &["repl"]);
    assert_snapshot!(repl.transcript());
}

#[test]
fn repl_replaces_an_enum_by_every_name_it_defines() {
    let sandbox = Sandbox::admitted("repl_enum_redefinition");
    let repl = sandbox.compiler_reading(PROMPT_ENUM_REDEFINITION, &["repl"]);
    assert_snapshot!(repl.transcript());
}

#[test]
fn repl_prints_a_warning_of_a_definition_once() {
    let sandbox = Sandbox::admitted("repl_warning");
    let repl = sandbox.compiler_reading(PROMPT_WARNING, &["repl"]);
    assert_snapshot!(repl.transcript());
}

#[test]
fn repl_reports_unreadable_input() {
    let sandbox = Sandbox::admitted("repl_unreadable_input");
    let repl = sandbox.compiler_reading(PROMPT_NOT_UTF8, &["repl"]);
    assert_eq!(repl.assert_exit_code(2).stdout(), "2\n");
    assert_eq!(
        repl.stderr(),
        "error: cannot read standard input: stream did not contain valid UTF-8\n"
    );
}

#[test]
fn assert_runs_at_the_prompt() {
    let sandbox = Sandbox::admitted("assert_prompt");
    let prompt = sandbox.compiler_reading(
        "(use prelude/test assert)\n(assert (= 1 1))\n(println \"passed\")\n(assert (= 1 2))\n",
        &["repl"],
    );
    assert_eq!(prompt.assert_exit_code(0).stdout(), "passed\n");
    assert!(
        prompt
            .stderr()
            .contains("assertion failed at <input 4>:1:1: (assert (= 1 2))\nleft:  1\nright: 2\n"),
        "{}",
        prompt.stderr()
    );
}
