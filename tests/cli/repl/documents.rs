use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

const PROMPT_DOC: &str =
    "(defn twice (x) \"Doubles a number.\" (* 2 x))\n(doc twice)\n(doc-page twice)\n";
const PROMPT_DOCUMENTED_UNBOUND_NAME: &str =
    "(use prelude/macros document)\n(document (nope) \"Says nothing.\")\n(println 1)\n";
const PROMPT_DOCUMENT_ABOVE_ITS_DEFINITION: &str =
    "(use prelude/macros document)\n(document (h) \"Returns three.\")\n(defn h () 3)\n(h)\n";
const PROMPT_DOCUMENT_BELOW_ITS_DEFINITION: &str =
    "(use prelude/macros document)\n(defn g () 2)\n(document (g) \"Returns two.\")\n(doc g)\n";
const PROMPT_DOCUMENT_BESIDE_AN_EXPRESSION: &str =
    "(use prelude/macros document)\n(defn g () 2)\n(do (document (g) \"x\") (println 1))\n";
const PROMPT_DOCUMENT_ENTERED_AGAIN: &str = "(use prelude/macros document)\n(defn g () 2)\n(document (g) \"Returns two.\")\n(document (g) \"Returns seven.\")\n(doc g)\n";
const PROMPT_DOCUMENT_LEAVING_ANOTHER: &str = "(use prelude/macros document)\n(defn g () 2)\n(defn k () 3)\n(do (document (g) \"G\") (document (k) \"K\"))\n(document (g) \"G2\")\n(doc g)\n(doc k)\n";
const PROMPT_DOCUMENT_BESIDE_ITS_DEFINITION: &str = "(use prelude/macros document)\n(do (defn g () 2) (document (g) \"A\"))\n(document (g) \"B\")\n(doc g)\n";

#[test]
fn repl_prints_a_doc_page_as_text() {
    let sandbox = Sandbox::admitted("repl_doc");
    let repl = sandbox.compiler_reading(PROMPT_DOC, &["repl"]);
    assert_snapshot!(repl.transcript());
}

#[test]
fn repl_reports_a_document_of_an_unbound_name_once() {
    let sandbox = Sandbox::admitted("repl_undefined_documented_term");
    let repl = sandbox.compiler_reading(PROMPT_DOCUMENTED_UNBOUND_NAME, &["repl"]);
    assert_snapshot!(repl.transcript());
}

#[test]
fn repl_reports_a_document_entered_above_its_definition() {
    let sandbox = Sandbox::admitted("repl_document_above_its_definition");
    let repl = sandbox.compiler_reading(PROMPT_DOCUMENT_ABOVE_ITS_DEFINITION, &["repl"]);
    assert_snapshot!(repl.transcript());
}

#[test]
fn repl_keeps_a_document_entered_alone() {
    let sandbox = Sandbox::admitted("repl_document_alone");
    let repl = sandbox.compiler_reading(PROMPT_DOCUMENT_BELOW_ITS_DEFINITION, &["repl"]);
    assert_snapshot!(repl.transcript());
}

#[test]
fn repl_runs_a_document_beside_an_expression() {
    let sandbox = Sandbox::admitted("repl_document_beside_an_expression");
    let repl = sandbox.compiler_reading(PROMPT_DOCUMENT_BESIDE_AN_EXPRESSION, &["repl"]);
    let output = repl.assert_exit_code(0);
    assert_eq!(output.stdout(), "1\n");
    assert_eq!(output.stderr(), "");
}

#[test]
fn repl_replaces_an_earlier_document_of_the_same_term() {
    let sandbox = Sandbox::admitted("repl_document_entered_again");
    let repl = sandbox.compiler_reading(PROMPT_DOCUMENT_ENTERED_AGAIN, &["repl"]);
    assert_snapshot!(repl.transcript());
}

#[test]
fn repl_reports_a_document_that_a_replacing_document_sets_aside() {
    let sandbox = Sandbox::admitted("repl_document_leaving_another");
    let repl = sandbox.compiler_reading(PROMPT_DOCUMENT_LEAVING_ANOTHER, &["repl"]);
    assert_snapshot!(repl.transcript());
}

#[test]
fn repl_keeps_a_document_entered_beside_its_definition() {
    let sandbox = Sandbox::admitted("repl_document_beside_its_definition");
    let repl = sandbox.compiler_reading(PROMPT_DOCUMENT_BESIDE_ITS_DEFINITION, &["repl"]);
    assert_snapshot!(repl.transcript());
}
