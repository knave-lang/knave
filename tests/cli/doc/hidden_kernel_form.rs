use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

#[test]
fn doc_marks_the_page_of_a_hidden_kernel_form_with_its_import() {
    let sandbox = Sandbox::admitted("doc_hidden_kernel_form");
    let doc = sandbox.compiler(&["doc", "new"]);
    assert_snapshot!(doc.assert_exit_code(0).stdout());
}

#[test]
fn doc_types_marks_the_page_of_a_hidden_kernel_form_with_no_type_line() {
    let sandbox = Sandbox::admitted("doc_types_hidden_kernel_form");
    let doc = sandbox.compiler(&["doc", "--types", "trait"]);
    assert!(
        doc.assert_exit_code(0)
            .stdout()
            .starts_with("(trait name (method type) ...)\n\nNeeds `(use kernel trait)`.\n\n")
    );
}

#[test]
fn doc_of_a_kernel_form_the_program_imports_names_no_import() {
    let sandbox = Sandbox::admitted("doc_imported_kernel_form")
        .with_file("main.knv", "(use kernel new)\n\n(defn main ())\n");
    let doc = sandbox.compiler(&["doc", "--file", "main.knv", "new"]);
    assert!(
        doc.assert_exit_code(0)
            .stdout()
            .starts_with("(new name (field value) ...)\n\nBuilds a struct value")
    );
}

#[test]
fn doc_prefers_a_program_s_own_name_to_a_hidden_kernel_form() {
    let sandbox = Sandbox::admitted("doc_kernel_form_name_taken").with_file(
        "main.knv",
        "(defn field ()\n  \"Counts the crops.\"\n  3)\n",
    );
    let doc = sandbox.compiler(&["doc", "--file", "main.knv", "field"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "(defn field ())\n\nCounts the crops.\n"
    );
}
