use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

const BROKEN_CALLEE: &str =
    "(defn f (x)\n  (+ x \"one\"))\n(defn g (x)\n  (* x 2))\n(defn h (x)\n  (f x))\n";
const VALUE_TYPED_BY_A_BROKEN_CALLER: &str = "(def nothing none)\n(defn f ()\n  (+ (unwrap-or nothing 1) \"one\"))\n(defn g (x)\n  (* x 2))\n(defn absent ()\n  nothing)\n";
const DEFINITION_THAT_DOES_NOT_EXPAND: &str =
    "(defn f (x)\n  (let))\n(defn h (x)\n  (f x))\n(defn g (x)\n  (* x 2))\n";
const BROKEN_MACRO: &str = "(defmacro twice (x)\n  (let))\n(defn g (x)\n  (* x 2))\n";
const BROKEN_MACRO_HELPER: &str =
    "(defn helper (x)\n  (let))\n(defmacro same (x)\n  (helper x))\n(defn g (x)\n  (* x 2))\n";
const BROKEN_IMPL: &str = "(deftrait sized\n  (area (fn ((ref self)) int)))\n(defstruct square :side int)\n(impl sized square\n  (area (self)\n    \"wide\"))\n(defn make ()\n  (->square :side 1))\n(defn g (x)\n  (* x 2))\n";
const BROKEN_SIGNATURE: &str =
    "(type f (fn (missing) int))\n(defn f (x)\n  1)\n(defn g (x)\n  (* x 2))\n";
const DEFINED_TWICE: &str = "(defn f (x)\n  x)\n(defn f (x)\n  (* x 3))\n(defn g (x)\n  (* x 2))\n";
const BROKEN_LIBRARY: &str =
    "(export thing side)\n(def side 3)\n(defn thing (x)\n  (+ x \"one\"))\n";
const LIBRARY_USER: &str =
    "(use library thing side)\n(defn h (x)\n  (thing x))\n(defn g (x)\n  (* x 2))\n";
const BROKEN_AFTER_ITS_FIRST_FORM: &str =
    "(defn f (x)\n  (println \"in f\")\n  (+ x \"one\"))\n(defn g (x)\n  (* x 2))\n";
const BROKEN_DERIVE: &str = "(defstruct callback :run (fn (int) int))\n(derive callback eq)\n(defn make ()\n  (->callback :run (fn (x) x)))\n(defn g (x)\n  (* x 2))\n";
const TRAIT_AND_METHOD_OF_ONE_NAME: &str =
    "(deftrait area\n  (area (fn ((ref self)) missing)))\n(defn g (x)\n  (* x 2))\n";
const FIELD_READER_OF_A_BROKEN_STRUCT: &str = "(defstruct pair :left int :right missing)\n(defn left (p)\n  (:left p))\n(defn g (x)\n  (* x 2))\n";
const FIELD_OF_TWO_STRUCTS: &str = "(defstruct pair :left int :right missing)\n(defstruct page :left int)\n(defn margin ()\n  (:left (->page :left 4)))\n";
const DO_WITH_A_BROKEN_SIBLING: &str =
    "(defn f (x)\n  (+ x \"one\"))\n(do\n  (defn a (x) (f x))\n  (defn b (x) (* x 5)))\n";
const LIBRARY_WITH_ITS_OWN_IMPORTS: &str = "(use prelude/test deftest assert)\n(use prelude/syntax let)\n(export thing)\n(defn thing (x)\n  (+ x \"one\"))\n";
const SOUND_LIBRARY: &str = "(export twice helper)\n(defn helper (x)\n  (* x 2))\n(defmacro twice (x)\n  (template (helper (unquote x))))\n";
const USER_OF_THE_SOUND_LIBRARY: &str =
    "(use sound helper)\n(export thing)\n(defn thing (x)\n  (+ (helper x) \"one\"))\n";
const LIBRARY_IMPORTER: &str = "(use library thing)\n(export other)\n(defn other (x)\n  x)\n";
const MODULE: &str = "session.knv";

struct Evaluation {
    sandbox: Sandbox,
}

impl Evaluation {
    fn of(name: &str, module: &str) -> Self {
        Self {
            sandbox: Sandbox::admitted(name).with_file(MODULE, module),
        }
    }

    fn with_file(self, file: &str, text: &str) -> Self {
        Self {
            sandbox: self.sandbox.with_file(file, text),
        }
    }

    fn beside_library(name: &str, module: &str) -> Self {
        Self::of(name, module).with_file("library.knv", BROKEN_LIBRARY)
    }

    fn transcript(&self, forms: &str) -> String {
        self.sandbox.compiler(&["eval", MODULE, forms]).transcript()
    }

    fn transcript_at(&self, line: &str, column: &str, forms: &str) -> String {
        self.sandbox
            .compiler(&["eval", "--line", line, "--column", column, MODULE, forms])
            .transcript()
    }

    fn json(&self, forms: &str) -> String {
        self.sandbox
            .compiler(&["eval", "--json", MODULE, forms])
            .transcript()
    }
}

#[test]
fn eval_runs_a_form_that_does_not_reach_the_broken_definition() {
    let evaluation = Evaluation::of("eval_unreached_broken", BROKEN_CALLEE);
    assert_snapshot!(evaluation.transcript("(g 1)"));
}

#[test]
fn eval_reports_the_broken_definition_that_a_form_names() {
    let evaluation = Evaluation::of("eval_named_broken", BROKEN_CALLEE);
    assert_snapshot!(evaluation.transcript("(f 1)"));
}

#[test]
fn eval_reports_the_broken_definition_that_a_form_reaches_through_another() {
    let evaluation = Evaluation::of("eval_reached_broken", BROKEN_CALLEE);
    assert_eq!(
        evaluation.transcript("(h 1)"),
        evaluation.transcript("(f 1)")
    );
}

#[test]
fn eval_exits_with_the_code_of_a_program_that_runs_beside_a_broken_definition() {
    let module =
        format!("{BROKEN_CALLEE}(def exit (rust \"std::process::exit({{0}})\" (fn (i32) unit)))\n");
    let evaluation = Evaluation::of("eval_exit_beside_broken", &module);
    let eval = evaluation.sandbox.compiler(&["eval", MODULE, "(exit 7)"]);
    assert!(eval.assert_exit_code(7).stderr().contains("set aside `f`"));
}

#[test]
fn eval_json_writes_a_set_aside_definition_as_a_note_without_a_code() {
    let evaluation = Evaluation::of("eval_json_set_aside", BROKEN_CALLEE);
    assert_snapshot!(evaluation.json("(g 1)"));
}

#[test]
fn eval_sets_aside_a_definition_that_a_removal_breaks() {
    let evaluation = Evaluation::of("eval_removal_breaks", VALUE_TYPED_BY_A_BROKEN_CALLER);
    assert_snapshot!(evaluation.transcript("(g 1)"));
}

#[test]
fn eval_reports_a_reached_definition_that_a_removal_breaks() {
    let evaluation = Evaluation::of("eval_removal_reached", VALUE_TYPED_BY_A_BROKEN_CALLER);
    assert_snapshot!(evaluation.transcript("(absent)"));
}

#[test]
fn eval_notes_a_broken_definition_beside_an_error_of_the_forms() {
    let evaluation = Evaluation::of("eval_form_error_beside_broken", BROKEN_CALLEE);
    assert_snapshot!(evaluation.transcript("(missing 1)"));
}

#[test]
fn eval_runs_beside_a_definition_that_does_not_expand() {
    let evaluation = Evaluation::of("eval_unexpanded", DEFINITION_THAT_DOES_NOT_EXPAND);
    assert_snapshot!(evaluation.transcript("(g 1)"));
}

#[test]
fn eval_reports_a_reached_definition_that_does_not_expand() {
    let evaluation = Evaluation::of("eval_reached_unexpanded", DEFINITION_THAT_DOES_NOT_EXPAND);
    assert_snapshot!(evaluation.transcript("(h 1)"));
}

#[test]
fn eval_reports_the_broken_macro_that_a_form_calls() {
    let evaluation = Evaluation::of("eval_broken_macro", BROKEN_MACRO);
    assert_snapshot!(evaluation.transcript("(twice 1)"));
}

#[test]
fn eval_reports_the_broken_function_that_a_called_macro_runs() {
    let evaluation = Evaluation::of("eval_broken_macro_helper", BROKEN_MACRO_HELPER);
    assert_snapshot!(evaluation.transcript("(same 1)"));
}

#[test]
fn eval_runs_a_form_that_names_no_type_of_a_broken_impl() {
    let evaluation = Evaluation::of("eval_unreached_impl", BROKEN_IMPL);
    assert_snapshot!(evaluation.transcript("(g 1)"));
}

#[test]
fn eval_reports_a_broken_impl_of_a_type_that_a_form_reaches() {
    let evaluation = Evaluation::of("eval_reached_impl", BROKEN_IMPL);
    assert_snapshot!(evaluation.transcript("(make)"));
}

#[test]
fn eval_reports_a_broken_derive_of_a_type_that_a_form_reaches() {
    let evaluation = Evaluation::of("eval_reached_derive", BROKEN_DERIVE);
    assert_snapshot!(evaluation.transcript("(make) (g 1)"));
}

#[test]
fn eval_names_a_trait_and_its_method_of_one_name_once() {
    let evaluation = Evaluation::of("eval_trait_and_method", TRAIT_AND_METHOD_OF_ONE_NAME);
    assert_snapshot!(evaluation.transcript("(g 1)"));
}

#[test]
fn eval_reports_a_broken_signature_of_a_name_that_a_form_names() {
    let evaluation = Evaluation::of("eval_broken_signature", BROKEN_SIGNATURE);
    assert_snapshot!(evaluation.transcript("(f 1)"));
}

#[test]
fn eval_reports_a_name_defined_twice_that_a_form_names() {
    let evaluation = Evaluation::of("eval_defined_twice", DEFINED_TWICE);
    assert_snapshot!(evaluation.transcript("(f 1)"));
}

#[test]
fn eval_sets_aside_the_use_of_a_broken_module() {
    let evaluation = Evaluation::beside_library("eval_unreached_library", LIBRARY_USER);
    assert_snapshot!(evaluation.transcript("(g 1)"));
}

#[test]
fn eval_reports_the_broken_module_that_a_form_reaches() {
    let evaluation = Evaluation::beside_library("eval_reached_library", LIBRARY_USER);
    assert_snapshot!(evaluation.transcript("(h 1)"));
}

#[test]
fn eval_runs_a_form_inside_a_broken_definition() {
    let evaluation = Evaluation::of("eval_inside_broken", BROKEN_AFTER_ITS_FIRST_FORM);
    assert_snapshot!(evaluation.transcript_at("2", "3", "(println \"in f\")"));
}

#[test]
fn eval_reports_an_evaluated_definition_that_reaches_a_broken_one() {
    let evaluation = Evaluation::of("eval_definition_reaches_broken", BROKEN_CALLEE);
    assert_snapshot!(evaluation.transcript_at("5", "1", "(defn h (x)\n  (f x))"));
}

#[test]
fn eval_reports_a_broken_struct_whose_field_a_form_reads() {
    let evaluation = Evaluation::of("eval_broken_field", FIELD_READER_OF_A_BROKEN_STRUCT);
    assert_snapshot!(evaluation.transcript("(left 1)"));
}

#[test]
fn eval_notes_a_broken_struct_once_beside_a_reader_of_its_field() {
    let evaluation = Evaluation::of("eval_noted_field", FIELD_READER_OF_A_BROKEN_STRUCT);
    assert_snapshot!(evaluation.transcript("(g 1)"));
}

#[test]
fn eval_reads_a_field_that_a_broken_struct_declares_too() {
    let evaluation = Evaluation::of("eval_shared_field", FIELD_OF_TWO_STRUCTS);
    assert_snapshot!(evaluation.transcript("(margin)"));
}

#[test]
fn eval_reports_a_broken_sibling_of_an_evaluated_definition_in_a_do() {
    let evaluation = Evaluation::of("eval_broken_sibling", DO_WITH_A_BROKEN_SIBLING);
    assert_snapshot!(evaluation.transcript_at("5", "3", "(defn b (x) (* x 5))"));
}

#[test]
fn eval_runs_a_form_that_uses_a_name_that_a_broken_library_imports() {
    let evaluation = Evaluation::of(
        "eval_library_imports",
        "(use library thing)\n(defn g (x)\n  (let (y x) (* y 2)))\n",
    )
    .with_file("library.knv", LIBRARY_WITH_ITS_OWN_IMPORTS);
    assert_snapshot!(evaluation.transcript("(println (g 1))"));
}

#[test]
fn eval_runs_a_macro_that_names_a_function_that_a_broken_library_imports() {
    let evaluation = Evaluation::of(
        "eval_shared_library",
        "(use sound twice)\n(use library thing)\n",
    )
    .with_file("sound.knv", SOUND_LIBRARY)
    .with_file("library.knv", USER_OF_THE_SOUND_LIBRARY);
    assert_snapshot!(evaluation.transcript("(twice 2)"));
}

#[test]
fn eval_reports_a_broken_library_once_when_two_uses_reach_it() {
    let evaluation = Evaluation::beside_library(
        "eval_library_twice",
        "(use first other)\n(use second another)\n(defn g (x)\n  (* x 2))\n",
    )
    .with_file("first.knv", LIBRARY_IMPORTER)
    .with_file("second.knv", &LIBRARY_IMPORTER.replace("other", "another"));
    assert_snapshot!(evaluation.transcript("(g 1)"));
}

#[test]
fn eval_reports_a_broken_library_that_the_second_use_reaches() {
    let evaluation = Evaluation::beside_library(
        "eval_library_second_use",
        "(use first other)\n(use second another)\n",
    )
    .with_file("first.knv", LIBRARY_IMPORTER)
    .with_file("second.knv", &LIBRARY_IMPORTER.replace("other", "another"));
    assert_snapshot!(evaluation.transcript("(another 1)"));
}
