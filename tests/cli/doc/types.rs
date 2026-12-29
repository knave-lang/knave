use super::TRUE_PAGE;
use crate::support::programs::{OTHER_DEFINITION_FAILS, PAGE_PROGRAM, TWICE_PAGE};
use crate::support::sandbox::Sandbox;

const IF_PAGE: &str = "(if test then else)\n\nEvaluates `then` when the test is true, and `else` otherwise.\n\nIt emits a Rust `if` with an `else`.\n\n(if (> 2 1) \"yes\" \"no\")\n=> \"yes\"\n";
const MACRO_STRUCT_BESIDE_A_DEF: &str = "(defrule my-struct ((n) (do (defstruct n \"A documented struct.\" :x i64))))\n(my-struct point)\n(def point 1)\n(defn main () (do))\n";
const TYPED_PROGRAM: &str = "(defn twice (x) \"Doubles a number.\" (* 2 x))\n(defn same (x) x)\n(defstruct point :x i64 :y i64)\n(def limit 10)\n(defn area (:width i64 :height i64) (* width height))\n(defn main () (println (twice limit)))\n";
const DOCUMENTED_STRUCT_BESIDE_A_FUNCTION: &str = "(defstruct point \"A point on a grid.\" :x i64 :y i64)\n(defn point () (->point 1 2))\n(defn main () (do))\n";
const DOCUMENTED_FUNCTION_BESIDE_A_STRUCT: &str = "(defstruct point :x i64 :y i64)\n(defn point () \"Makes the origin.\" (->point 0 0))\n(defn main () (do))\n";
const UNDOCUMENTED_DEF_BESIDE_A_STRUCT: &str =
    "(defstruct point :x i64 :y i64)\n(def point 3)\n(defn main () (do))\n";
const UNDOCUMENTED_FUNCTION_BESIDE_A_STRUCT: &str =
    "(defstruct point :x i64 :y i64)\n(defn point () (->point 1 2))\n(defn main () (do))\n";
const OWN_DEFINITION_FAILS: &str =
    "(defn twice (x) \"Doubles a number.\" (+ x \"a\"))\n(defn main () (do))\n";
const SHADOWING_SUM: &str =
    "(defn sum (left right) (+ left right))\n(defn main () (println (sum 1 2)))\n";
const NUMBERS: &str = "(export twice)\n\n(defn twice (x) \"Doubles a number.\" (* 2 x))\n";
const NUMBERS_ENTRY: &str = "(use lib/numbers twice)\n\n(defn main () (println (twice 21)))\n";
const TWICE_TYPE: &str = "(type twice (fn (int) int))";
const POINT_TYPE: &str = "(type point (fn () point))";

#[test]
fn doc_types_prints_the_inferred_type_above_the_page() {
    let sandbox = Sandbox::admitted("doc_types").with_file("prog.knv", TYPED_PROGRAM);
    assert_eq!(
        sandbox.typed_page(&["--file", "prog.knv", "twice"]),
        format!("{TWICE_TYPE}\n\n{TWICE_PAGE}")
    );
}

#[test]
fn doc_types_takes_the_flag_after_the_term() {
    let sandbox = Sandbox::admitted("doc_types_after_term").with_file("prog.knv", TYPED_PROGRAM);
    let doc = sandbox.compiler(&["doc", "twice", "--file", "prog.knv", "--types"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        format!("{TWICE_TYPE}\n\n{TWICE_PAGE}")
    );
}

#[test]
fn doc_types_prints_the_generic_type_of_an_uncalled_function() {
    let sandbox = Sandbox::admitted("doc_types_generic").with_file("prog.knv", TYPED_PROGRAM);
    assert_eq!(
        sandbox.typed_page(&["--file", "prog.knv", "same"]),
        "(type same (where (a) (fn (a) a)))\n\n(defn same (x))\n\nNo documentation.\n"
    );
}

#[test]
fn doc_types_prints_no_type_for_a_macro() {
    let sandbox = Sandbox::admitted("doc_types_macro");
    assert_eq!(
        sandbox.typed_page(&["when"]),
        "(when test body ...)\n\nRuns the body when the test is true.\n\nIt returns unit when the test is false. The body must return unit, and so\ndoes the call.\n\n(let (total 0)\n  (when (> 2 1) (set! total 5))\n  (= total 5))\n=> true\n\n(let (total 0)\n  (when (> 1 2) (set! total 9))\n  (= total 0))\n=> true\n"
    );
}

#[test]
fn doc_types_prints_no_type_for_a_kernel_form() {
    let sandbox = Sandbox::admitted("doc_types_kernel_form");
    assert_eq!(sandbox.typed_page(&["if"]), IF_PAGE);
}

#[test]
fn doc_types_prints_the_type_of_a_prelude_function() {
    let sandbox = Sandbox::admitted("doc_types_prelude");
    assert_eq!(
        sandbox.typed_page(&["sum"]),
        "(type sum (where ((n number)) (fn ((iterator n)) n)))\n\n(defn sum (values))\n\nAdds the items of an iterator from left to right.\n\nAn empty iterator gives 0. An overflow panics in a debug build, as `+`\ndoes. A vector passes and yields copies of its numbers. `(iter items)` is an\nerror, as its items are borrows, and so is a map.\n\n(sum (vec 1 2 3))\n=> 6\n\n(-> (range 0 0) sum)\n=> 0\n"
    );
}

#[test]
fn doc_types_prints_no_type_for_a_struct() {
    let sandbox = Sandbox::admitted("doc_types_struct").with_file("prog.knv", TYPED_PROGRAM);
    assert_eq!(
        sandbox.typed_page(&["--file", "prog.knv", "point"]),
        "(defstruct point)\n\nNo documentation.\n"
    );
}

#[test]
fn doc_types_prints_the_type_of_a_struct_constructor() {
    let sandbox = Sandbox::admitted("doc_types_constructor").with_file("prog.knv", TYPED_PROGRAM);
    assert_eq!(
        sandbox.typed_page(&["--file", "prog.knv", "->point"]),
        "(type ->point (fn (int int) point))\n\n(defstruct point)\n\nNo documentation.\n"
    );
}

#[test]
fn doc_types_prints_the_type_of_a_function_with_keyword_parameters() {
    let sandbox = Sandbox::admitted("doc_types_keyword").with_file("prog.knv", TYPED_PROGRAM);
    assert_eq!(
        sandbox.typed_page(&["--file", "prog.knv", "area"]),
        "(type area (fn (int int) int))\n\n(defn area (:width i64 :height i64))\n\nNo documentation.\n"
    );
}

#[test]
fn doc_types_prints_the_type_of_a_plain_definition() {
    let sandbox = Sandbox::admitted("doc_types_plain").with_file("prog.knv", TYPED_PROGRAM);
    assert_eq!(
        sandbox.typed_page(&["--file", "prog.knv", "limit"]),
        "(type limit int)\n\n(def limit)\n\nNo documentation.\n"
    );
}

#[test]
fn doc_types_prints_no_type_for_a_value_that_no_definition_binds() {
    let sandbox = Sandbox::admitted("doc_types_literal");
    assert_eq!(sandbox.typed_page(&["true"]), TRUE_PAGE);
}

#[test]
fn doc_types_prints_no_type_above_a_grouped_struct_page_beside_a_value() {
    let sandbox =
        Sandbox::admitted("doc_types_same_header").with_file("prog.knv", MACRO_STRUCT_BESIDE_A_DEF);
    assert_eq!(
        sandbox.typed_page(&["--file", "prog.knv", "point"]),
        "(defstruct point)\n\nA documented struct.\n"
    );
}

#[test]
fn doc_types_prints_no_type_above_a_documented_struct_beside_a_function() {
    let sandbox = Sandbox::admitted("doc_types_documented_struct")
        .with_file("prog.knv", DOCUMENTED_STRUCT_BESIDE_A_FUNCTION);
    assert_eq!(
        sandbox.typed_page(&["--file", "prog.knv", "point"]),
        "(defstruct point)\n\nA point on a grid.\n"
    );
}

#[test]
fn doc_types_prints_the_type_of_a_documented_function_beside_a_struct() {
    let sandbox = Sandbox::admitted("doc_types_documented_function")
        .with_file("prog.knv", DOCUMENTED_FUNCTION_BESIDE_A_STRUCT);
    assert_eq!(
        sandbox.typed_page(&["--file", "prog.knv", "point"]),
        format!("{POINT_TYPE}\n\n(defn point ())\n\nMakes the origin.\n")
    );
}

#[test]
fn doc_types_prints_the_type_of_an_undocumented_function_beside_a_struct() {
    let sandbox = Sandbox::admitted("doc_types_undocumented_function")
        .with_file("prog.knv", UNDOCUMENTED_FUNCTION_BESIDE_A_STRUCT);
    assert_eq!(
        sandbox.typed_page(&["--file", "prog.knv", "point"]),
        format!("{POINT_TYPE}\n\n(defn point ())\n\nNo documentation.\n")
    );
}

#[test]
fn doc_types_prints_the_type_of_an_undocumented_def_beside_a_struct() {
    let sandbox = Sandbox::admitted("doc_types_undocumented_def")
        .with_file("prog.knv", UNDOCUMENTED_DEF_BESIDE_A_STRUCT);
    assert_eq!(
        sandbox.typed_page(&["--file", "prog.knv", "point"]),
        "(type point int)\n\n(def point)\n\nNo documentation.\n"
    );
}

#[test]
fn doc_types_prints_the_page_alone_when_another_definition_fails_to_type_check() {
    let sandbox =
        Sandbox::admitted("doc_types_other_fails").with_file("prog.knv", OTHER_DEFINITION_FAILS);
    let doc = sandbox.typed_lookup(&["--file", "prog.knv", "twice"]);
    assert!(doc.assert_exit_code(1).stderr().starts_with("error[L0401]"));
    assert_eq!(doc.stdout(), TWICE_PAGE);
}

#[test]
fn doc_types_prints_the_page_alone_when_its_own_definition_fails_to_type_check() {
    let sandbox =
        Sandbox::admitted("doc_types_own_fails").with_file("prog.knv", OWN_DEFINITION_FAILS);
    let doc = sandbox.typed_lookup(&["--file", "prog.knv", "twice"]);
    assert!(doc.assert_exit_code(1).stderr().starts_with("error[L0404]"));
    assert_eq!(doc.stdout(), TWICE_PAGE);
}

#[test]
fn doc_types_prints_the_type_of_an_imported_term() {
    let sandbox = Sandbox::admitted("doc_types_imported")
        .with_file("lib/numbers.knv", NUMBERS)
        .with_file("main.knv", NUMBERS_ENTRY);
    assert_eq!(
        sandbox.typed_page(&["--file", "main.knv", "twice"]),
        format!("{TWICE_TYPE}\n\n{TWICE_PAGE}")
    );
}

#[test]
fn doc_types_prints_the_type_of_the_definition_that_shadows_a_prelude_name() {
    let sandbox = Sandbox::admitted("doc_types_shadowing").with_file("main.knv", SHADOWING_SUM);
    assert_eq!(
        sandbox.typed_page(&["--file", "main.knv", "sum"]),
        "(type sum (fn (int int) int))\n\n(defn sum (left right))\n\nNo documentation.\n"
    );
}

#[test]
fn doc_types_leaves_a_page_in_the_program_untyped() {
    let sandbox = Sandbox::admitted("doc_types_in_program").with_file("prog.knv", PAGE_PROGRAM);
    let expanded = sandbox.compiler(&["expand", "prog.knv"]);
    assert!(
        expanded
            .assert_exit_code(0)
            .stdout()
            .contains(r#"(def page "(defn twice (x))\n\nDoubles a number.")"#)
    );
    assert_eq!(
        sandbox.typed_page(&["--file", "prog.knv", "page"]),
        "(type page str)\n\n(def page)\n\nNo documentation.\n"
    );
}
