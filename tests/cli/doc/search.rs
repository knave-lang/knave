use super::{GEOMETRY, GEOMETRY_ENTRY};
use crate::support::sandbox::Sandbox;

const DOCUMENTED_TWICE: &str = "(defn twice (x)\n  \"Doubles a number.\n\n  Handy for widgets.\"\n  (* 2 x))\n\n(defn main () (println (twice 2)))\n";

#[test]
fn doc_apropos_lists_the_prelude_names_that_hold_the_text() {
    let sandbox = Sandbox::admitted("doc_apropos");
    let doc = sandbox.compiler(&["doc", "(apropos sort)"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "(apropos sort)\n\ninto-sorted-map sort! sort-by! sorted-map\n"
    );
}

#[test]
fn doc_apropos_ignores_case() {
    let sandbox = Sandbox::admitted("doc_apropos_case");
    let doc = sandbox.compiler(&["doc", "(apropos SORT)"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "(apropos SORT)\n\ninto-sorted-map sort! sort-by! sorted-map\n"
    );
}

#[test]
fn doc_apropos_without_a_match_points_to_find_doc() {
    let sandbox = Sandbox::admitted("doc_apropos_none");
    let doc = sandbox.compiler(&["doc", "(apropos zzqx)"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "(apropos zzqx)\n\nNo matches. Try (find-doc zzqx) to search docstrings.\n"
    );
}

#[test]
fn doc_find_doc_without_a_match_succeeds() {
    let sandbox = Sandbox::admitted("doc_find_doc_none");
    let doc = sandbox.compiler(&["doc", "(find-doc zzqx)"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "(find-doc zzqx)\n\nNo matches.\n"
    );
}

#[test]
fn doc_find_doc_finds_a_term_through_the_body_of_its_docstring() {
    let sandbox = Sandbox::admitted("doc_find_doc_body").with_file("main.knv", DOCUMENTED_TWICE);
    let doc = sandbox.compiler(&["doc", "--file", "main.knv", "(find-doc widgets)"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "(find-doc widgets)\n\n(defn twice (x))\n    Doubles a number.\n"
    );
}

#[test]
fn doc_takes_a_search_text_that_starts_with_hyphens() {
    let sandbox = Sandbox::admitted("doc_search_hyphens");
    let doc = sandbox.compiler(&["doc", "(find-doc --zzqx)"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "(find-doc --zzqx)\n\nNo matches.\n"
    );
}

#[test]
fn doc_dir_lists_the_exports_of_a_module() {
    let sandbox = Sandbox::admitted("doc_dir_module")
        .with_file("geometry.knv", GEOMETRY)
        .with_file("main.knv", GEOMETRY_ENTRY);
    let doc = sandbox.compiler(&["doc", "--file", "main.knv", "(dir geometry)"]);
    assert_eq!(doc.assert_exit_code(0).stdout(), "(dir geometry)\n\narea\n");
}

#[test]
fn doc_dir_lists_the_names_of_the_entry_module() {
    let sandbox = Sandbox::admitted("doc_dir_entry").with_file("main.knv", DOCUMENTED_TWICE);
    let doc = sandbox.compiler(&["doc", "--file", "main.knv", "(dir)"]);
    assert_eq!(doc.assert_exit_code(0).stdout(), "(dir)\n\nmain twice\n");
}
