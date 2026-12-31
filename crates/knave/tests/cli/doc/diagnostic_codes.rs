use crate::support::sandbox::Sandbox;

#[test]
fn doc_prints_the_explanation_of_a_diagnostic_code() {
    let sandbox = Sandbox::admitted("doc_code_explanation");
    let doc = sandbox.compiler(&["doc", "L0501"]);
    let page = doc.assert_exit_code(0).stdout();
    assert_eq!(page.lines().next(), Some("L0501: use after move"));
    assert!(page.contains("## Erroneous example"));
}

#[test]
fn doc_looks_up_a_code_name_as_a_term() {
    let sandbox = Sandbox::admitted("doc_code_name");
    let doc = sandbox.compiler(&["doc", "--color", "never", "use-after-move"]);
    assert!(
        doc.assert_exit_code(1)
            .stderr()
            .starts_with("error[L0201]: cannot find `use-after-move` in this scope")
    );
}

#[test]
fn doc_looks_up_an_unknown_code_as_a_term() {
    let sandbox = Sandbox::admitted("doc_unknown_code");
    let doc = sandbox.compiler(&["doc", "--color", "never", "L0999"]);
    assert!(
        doc.assert_exit_code(1)
            .stderr()
            .starts_with("error[L0201]: cannot find `L0999` in this scope")
    );
}

#[test]
fn doc_explains_the_code_of_a_lint_rule_by_the_rule_s_docstring() {
    let sandbox = Sandbox::admitted("doc_rule_code");
    let doc = sandbox.compiler(&["doc", "--color", "never", "L0801"]);
    let page = doc.assert_exit_code(0).stdout();
    assert!(
        page.starts_with("L0801: unused binding\n\nReports a local binding that nothing reads")
    );
    assert!(page.contains("## Erroneous example\n\n```knave\n"));
}

#[test]
fn doc_explains_a_lint_code_by_the_docstring_where_its_wording_lives() {
    let sandbox = Sandbox::admitted("doc_link_code");
    let doc = sandbox.compiler(&["doc", "--color", "never", "L0802"]);
    let page = doc.assert_exit_code(0).stdout();
    assert_eq!(page.lines().next(), Some("L0802: unmatched link"));
    assert!(page.contains("## Erroneous example"));
}

#[test]
fn doc_explains_a_lint_of_the_compiler_by_its_code_page() {
    let sandbox = Sandbox::admitted("doc_compiler_lint_code");
    let doc = sandbox.compiler(&["doc", "L0803"]);
    let page = doc.assert_exit_code(0).stdout();
    assert_eq!(page.lines().next(), Some("L0803: unreachable arm"));
    assert!(page.contains("## Erroneous example"));
}

#[test]
fn doc_finds_a_lint_rule_by_its_name() {
    let sandbox = Sandbox::admitted("doc_rule_name");
    let doc = sandbox.compiler(&["doc", "--color", "never", "unused-binding"]);
    let page = doc.assert_exit_code(0).stdout();
    assert_eq!(page.lines().next(), Some("(unused-binding table binder)"));
}

#[test]
fn doc_explains_each_lint_rule_s_code_and_finds_it_by_its_name() {
    let sandbox = Sandbox::admitted("doc_parameter_rule");
    let code_page = sandbox.compiler(&["doc", "--color", "never", "L0806"]);
    let page = code_page.assert_exit_code(0).stdout();
    assert!(page.starts_with("L0806: unused parameter\n\nReports a function parameter"));
    let name_page = sandbox.compiler(&["doc", "--color", "never", "unused-parameter"]);
    let page = name_page.assert_exit_code(0).stdout();
    assert_eq!(page.lines().next(), Some("(unused-parameter table binder)"));
}

#[test]
fn doc_types_finds_a_lint_rule_by_its_name() {
    let sandbox = Sandbox::admitted("doc_types_rule_name");
    let doc = sandbox.compiler(&["doc", "--color", "never", "--types", "unused-binding"]);
    let page = doc.assert_exit_code(0).stdout();
    assert_eq!(page.lines().next(), Some("(unused-binding table binder)"));
}

#[test]
fn doc_looks_up_the_name_of_a_lint_of_the_compiler_as_a_term() {
    let sandbox = Sandbox::admitted("doc_compiler_lint_name");
    let doc = sandbox.compiler(&["doc", "--color", "never", "unreachable-arm"]);
    assert!(
        doc.assert_exit_code(1)
            .stderr()
            .starts_with("error[L0201]: cannot find `unreachable-arm` in this scope")
    );
}

#[test]
fn doc_prefers_a_program_s_own_name_to_a_lint_rule() {
    let sandbox = Sandbox::admitted("doc_rule_name_taken").with_file(
        "shelf.knv",
        "(defn unused-binding ()\n  \"Counts the shelves.\"\n  3)\n",
    );
    let doc = sandbox.compiler(&[
        "doc",
        "--color",
        "never",
        "--file",
        "shelf.knv",
        "unused-binding",
    ]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "(defn unused-binding ())\n\nCounts the shelves.\n"
    );
}
