use knave::language::Language;

use super::TRUE_PAGE;
use crate::support::programs::PADDING_TESTS;
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

const PROJECT_LINT_RULES: &str = "(use prelude/macros document)\n\n(export check-rule rule-names)\n\n(document (fake-rule table)\n  \"Reports nothing.\")\n\n(def rule-names (quote (fake-rule)))\n\n(def fake-rule (fn (table) table))\n\n(def check-rule (fn (rule table) table))\n";
const UNDOCUMENTED_ENTRY: &str = "(defn twice (x) (* 2 x))\n\n(defn main () (println (twice 2)))\n";
const SHADOWING_PAGE_BODY: &str = "(defrule doc-body ((term) 0))\n\n(defn main () (do))\n";
const SHADOWING_HEADER: &str = "(defrule doc-header ((term) 0))\n\n(defn main () (do))\n";
const THREADING_HEADER: &str = "(-> value form ...)";
const THREAD_LAST_HEADER: &str = "(->> value form ...)";
const MINUS_HEADER: &str = "(- number more ...)";
const FLAG_NAMED_DEF: &str = "(def --verbose 1)\n\n(defn main () (println --verbose))\n";
const FLAG_NAMED_DEF_PAGE: &str = "(def --verbose)\n\nNo documentation.\n";
const DEFN_HEADER: &str = "(defmacro defn (name parameters body ...))";
const SEPARATOR_TIP: &str = "write `knave doc -- <term>`";
const UNKNOWN_FLAG_ERROR: &str = "error: unexpected argument '--typo' found";

#[test]
fn doc_prints_the_page_of_a_prelude_term() {
    let sandbox = Sandbox::admitted("doc_prelude");
    let doc = sandbox.compiler(&["doc", "defn"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "(defmacro defn (name parameters body ...))\n\nDefines a function: (defn name (parameter ...) body ...).\n\nA string before at least one more body form is the docstring.\n\n```\n(defn twice (x)\n  \"Doubles a number.\"\n  (* 2 x))\n\n(twice 4)\n=> 8\n```\n"
    );
}

#[test]
fn doc_prints_the_header_that_documents_a_prelude_term() {
    let sandbox = Sandbox::admitted("doc_document_header");
    let doc = sandbox.compiler(&["doc", "str"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "(str part ...)\n\nBuilds a [string] from its parts.\n\nA string literal part is literal text, a `duration` part prints with Rust's\n`Debug`, as `250ms`, and any other part prints with [display]. `(str x)`\nemits `x.to_string()`, and `str` as a value is that one-part function, so\n`(map (iter years) str)` turns each year into a `string`.\n\n(str \"year \" 2026)\n=> \"year 2026\"\n\n(-> (vec 1 2) iter (map str) collect)\n=> (vec (str 1) (str 2))\n"
    );
}

#[test]
fn doc_prints_the_page_of_a_kernel_form() {
    let sandbox = Sandbox::admitted("doc_kernel_form");
    let doc = sandbox.compiler(&["doc", "match"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "(match value (pattern body ...) ...)\n\nEvaluates the body of the first arm whose pattern matches the value.\n\nAn arm's body is a [do], so its last form is the arm's value.\n\nA pattern is [_], a literal, a bare name, `(case pattern ...)`,\n`(case :field pattern ...)`, `(type-name pattern ...)` or\n`(type-name :field pattern ...)`. It emits a Rust `match`.\n\n(match 3 (0 \"zero\") (_ \"other\"))\n=> \"other\"\n\n(match (pair 1 2) ((pair left _) left))\n=> 1\n"
    );
}

#[test]
fn doc_prints_the_page_of_a_kernel_type() {
    let sandbox = Sandbox::admitted("doc_kernel_type");
    let doc = sandbox.compiler(&["doc", "int"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "int\n\nHolds an integer, Knave's default: a signed 64-bit integer, as Rust's\n`i64` is.\n\n`i64` is another name for this type. Write it where the width is the\npoint, as in a Rust template. A large collection of small numbers can\nuse [u8], [u16] or [i32] to save memory.\n\nAn integer literal whose type stays open defaults to `int`.\n\n(the int 3)\n=> 3\n\n(infer 1)\n=> \"int\"\n"
    );
}

#[test]
fn doc_of_f64_prints_the_page_of_float() {
    let sandbox = Sandbox::admitted("doc_float_other_name");
    let other = sandbox.compiler(&["doc", "f64"]);
    let shown = sandbox.compiler(&["doc", "float"]);
    assert_eq!(
        other.assert_exit_code(0).stdout(),
        shown.assert_exit_code(0).stdout()
    );
    assert!(shown.assert_exit_code(0).stdout().starts_with("float\n\n"));
}

#[test]
fn doc_of_another_name_of_a_kernel_type_prints_its_page() {
    let sandbox = Sandbox::admitted("doc_kernel_type_other_name");
    let other = sandbox.compiler(&["doc", "i64"]);
    let shown = sandbox.compiler(&["doc", "int"]);
    assert_eq!(
        other.assert_exit_code(0).stdout(),
        shown.assert_exit_code(0).stdout()
    );
}

#[test]
fn doc_prints_the_page_of_a_kernel_constant() {
    let sandbox = Sandbox::admitted("doc_kernel_constant");
    let doc = sandbox.compiler(&["doc", "true"]);
    assert_eq!(doc.assert_exit_code(0).stdout(), TRUE_PAGE);
}

#[test]
fn doc_prints_the_call_form_of_template() {
    let sandbox = Sandbox::admitted("doc_template");
    let doc = sandbox.compiler(&["doc", "template"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "(template form)\n\nBuilds a form from a quoted form with holes in it.\n\n`(unquote x)` puts the value of `x` in place, and `(splice xs)` puts each\nform of the list `xs` in place, as in\n`(template (def (unquote name) (splice body)))`.\n\n```\n(defmacro twice (x)\n  (template (* 2 (unquote x))))\n\n(twice 4)\n=> 8\n```\n"
    );
}

#[test]
fn doc_reads_the_lint_rules_of_the_compiler_s_own_prelude() {
    let sandbox = Sandbox::admitted("doc_rule_of_project_prelude")
        .with_file(&Language::project_file_name(), "(defproject shelf)\n")
        .with_file("src/main.knv", "(defn main () (println 1))\n")
        .with_file("prelude/lint.knv", PROJECT_LINT_RULES);
    let doc_of = |term: &str| {
        let arguments = ["doc", "--color", "never", "--file", "src/main.knv", term];
        sandbox.compiler(&arguments)
    };
    assert!(
        doc_of("fake-rule")
            .assert_exit_code(1)
            .stderr()
            .starts_with("error[L0201]: cannot find `fake-rule` in this scope")
    );
    let page = doc_of("unused-binding").assert_exit_code(0).stdout();
    assert_eq!(page.lines().next(), Some("(unused-binding table binder)"));
}

#[test]
fn doc_takes_a_term_that_starts_with_a_hyphen() {
    let sandbox = Sandbox::admitted("doc_hyphen");
    let doc = sandbox.compiler(&["doc", "->"]);
    let page = doc.assert_exit_code(0).stdout();
    assert_eq!(page.lines().next(), Some(THREADING_HEADER));
}

#[test]
fn doc_finds_the_page_of_assert_imported_from_prelude_test() {
    let sandbox = Sandbox::admitted("doc_imported_assert").with_file("main.knv", PADDING_TESTS);
    let doc = sandbox.compiler(&["doc", "--file", "main.knv", "assert"]);
    let page = doc.assert_exit_code(0).stdout();
    assert!(
        page.starts_with("(assert form)\n\nEnds the test with a failure unless `form` is true.")
    );
}

#[test]
fn doc_takes_the_thread_last_term() {
    let sandbox = Sandbox::admitted("doc_thread_last");
    let doc = sandbox.compiler(&["doc", "->>"]);
    let page = doc.assert_exit_code(0).stdout();
    assert_eq!(page.lines().next(), Some(THREAD_LAST_HEADER));
}

#[test]
fn doc_takes_the_minus_term() {
    let sandbox = Sandbox::admitted("doc_minus");
    let doc = sandbox.compiler(&["doc", "-"]);
    let page = doc.assert_exit_code(0).stdout();
    assert_eq!(page.lines().next(), Some(MINUS_HEADER));
}

#[test]
fn doc_takes_a_program_term_that_starts_with_two_hyphens_after_the_separator() {
    let sandbox =
        Sandbox::admitted("doc_separated_program_term").with_file("main.knv", FLAG_NAMED_DEF);
    let doc = sandbox.compiler(&["doc", "--file", "main.knv", "--", "--verbose"]);
    assert_eq!(doc.assert_exit_code(0).stdout(), FLAG_NAMED_DEF_PAGE);
}

#[test]
fn doc_takes_a_prelude_term_after_the_separator() {
    let sandbox = Sandbox::admitted("doc_separated_prelude_term");
    let doc = sandbox.compiler(&["doc", "--", "defn"]);
    let page = doc.assert_exit_code(0).stdout();
    assert_eq!(page.lines().next(), Some(DEFN_HEADER));
}

#[test]
fn doc_reports_a_term_before_and_after_the_separator() {
    let sandbox = Sandbox::admitted("doc_term_on_both_sides");
    sandbox
        .compiler(&["doc", "defn", "--", "if"])
        .assert_exit_code(2);
}

#[test]
fn doc_reports_an_unknown_flag_before_the_term() {
    let sandbox = Sandbox::admitted("doc_unknown_flag_before_term");
    let doc = sandbox.compiler(&["doc", "--typo", "twice"]);
    let stderr = doc.assert_exit_code(2).stderr();
    assert_eq!(stderr.lines().next(), Some(UNKNOWN_FLAG_ERROR));
    assert!(stderr.contains(SEPARATOR_TIP), "{stderr}");
}

#[test]
fn doc_reports_an_unknown_flag_in_place_of_the_term() {
    let sandbox = Sandbox::admitted("doc_unknown_flag_as_term");
    let doc = sandbox.compiler(&["doc", "--typo"]);
    let stderr = doc.assert_exit_code(2).stderr();
    assert_eq!(stderr.lines().next(), Some(UNKNOWN_FLAG_ERROR));
}

#[test]
fn doc_reports_a_second_term() {
    let sandbox = Sandbox::admitted("doc_second_term");
    let doc = sandbox.compiler(&["doc", "defn", "defmacro"]);
    let stderr = doc.assert_exit_code(2).stderr();
    assert_eq!(
        stderr.lines().next(),
        Some("error: unexpected argument 'defmacro' found")
    );
}

#[test]
fn doc_prints_the_page_of_an_undocumented_term() {
    let sandbox = Sandbox::admitted("doc_undocumented").with_file("main.knv", UNDOCUMENTED_ENTRY);
    let doc = sandbox.compiler(&["doc", "--file", "main.knv", "twice"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "(defn twice (x))\n\nNo documentation.\n"
    );
}

#[test]
fn doc_suggests_a_close_name_for_an_unknown_term() {
    let sandbox = Sandbox::admitted("doc_unknown");
    let doc = sandbox.compiler(&["doc", "defm"]);
    assert_snapshot!(doc.assert_exit_code(1).stderr());
}

#[test]
fn doc_rejects_a_term_that_is_not_one_term() {
    let sandbox = Sandbox::admitted("doc_not_one_name");
    let doc = sandbox.compiler(&["doc", "x y"]);
    assert_eq!(
        doc.assert_exit_code(2).stderr(),
        "error: `x y` is not one term\n"
    );
}

#[test]
fn doc_rejects_a_term_that_does_not_read() {
    let sandbox = Sandbox::admitted("doc_unreadable_term");
    let doc = sandbox.compiler(&["doc", "("]);
    assert!(doc.assert_exit_code(2).stderr().starts_with("error[L0101]"));
}

#[test]
fn doc_reports_an_unreadable_file_as_a_usage_error() {
    let sandbox = Sandbox::admitted("doc_unreadable_file");
    let doc = sandbox.compiler(&["doc", "--file", "missing.knv", "defn"]);
    assert!(
        doc.assert_exit_code(2)
            .stderr()
            .starts_with("error: cannot read `missing.knv`")
    );
}

#[test]
fn doc_rejects_a_term_that_is_not_one_term_before_reading_the_file() {
    let sandbox = Sandbox::admitted("doc_term_before_file");
    let doc = sandbox.compiler(&["doc", "--file", "missing.knv", "x y"]);
    assert_eq!(
        doc.assert_exit_code(2).stderr(),
        "error: `x y` is not one term\n"
    );
}

#[test]
fn doc_rejects_a_shadowing_page_body_that_returns_no_string() {
    let sandbox = Sandbox::admitted("doc_shadowed").with_file("main.knv", SHADOWING_PAGE_BODY);
    let doc = sandbox.compiler(&["doc", "--file", "main.knv", "main"]);
    assert_eq!(
        doc.assert_exit_code(1).stderr(),
        "error: `doc-body` did not expand to a string\n"
    );
}

#[test]
fn doc_rejects_a_shadowing_header_that_returns_no_string() {
    let sandbox = Sandbox::admitted("doc_shadowed_header").with_file("main.knv", SHADOWING_HEADER);
    let doc = sandbox.compiler(&["doc", "--file", "main.knv", "main"]);
    assert_eq!(
        doc.assert_exit_code(1).stderr(),
        "error: `doc-header` did not expand to a string\n"
    );
}
