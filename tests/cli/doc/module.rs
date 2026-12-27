use super::{GEOMETRY, GEOMETRY_ENTRY};
use crate::support::sandbox::Sandbox;

const DOCUMENTED_GEOMETRY: &str = "(module \"Shapes on a grid.\")\n\n(export area perimeter)\n\n(defn area (width height)\n  \"Multiplies two sides.\"\n  (* width height))\n\n(defn perimeter (width height)\n  (* 2 (+ width height)))\n\n(defn helper (x)\n  \"Not exported.\"\n  x)\n";
const GEOMETRY_PAGE: &str = "(module geometry)\n\nShapes on a grid.\n\n(defn area (width height))\n    Multiplies two sides.\n(defn perimeter (width height))\n";
const DOCUMENTED_ENTRY: &str =
    "(module \"Prints an area.\")\n\n(export main)\n\n(defn main ()\n  (println 6))\n";
const MODULE_BINDING_ENTRY: &str =
    "(use geometry area)\n\n(def module 1)\n\n(defn main ()\n  (println (area module 3)))\n";
const SHADOWING_GEOMETRY_ENTRY: &str =
    "(use geometry area)\n\n(def geometry 1)\n\n(defn main ()\n  (println (area geometry 3)))\n";

#[test]
fn doc_prints_the_page_of_an_imported_term() {
    let sandbox = Sandbox::admitted("doc_imported")
        .with_file("geometry.knv", GEOMETRY)
        .with_file("main.knv", GEOMETRY_ENTRY);
    let doc = sandbox.compiler(&["doc", "--file", "main.knv", "area"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "(defn area (width height))\n\nMultiplies a width by a height.\n"
    );
}

#[test]
fn doc_prints_the_page_of_an_imported_module() {
    let sandbox = Sandbox::admitted("doc_module")
        .with_file("geometry.knv", DOCUMENTED_GEOMETRY)
        .with_file("main.knv", GEOMETRY_ENTRY);
    let doc = sandbox.compiler(&["doc", "--file", "main.knv", "(module geometry)"]);
    assert_eq!(doc.assert_exit_code(0).stdout(), GEOMETRY_PAGE);
}

#[test]
fn doc_prints_the_page_of_a_prelude_module() {
    let sandbox = Sandbox::admitted("doc_prelude_module");
    let doc = sandbox.compiler(&["doc", "(module prelude/vec)"]);
    let page = doc.assert_exit_code(0).stdout();
    let lines: Vec<&str> = page.lines().take(6).collect();
    assert_eq!(
        lines,
        [
            "(module prelude/vec)",
            "",
            "Builds, reads and reorders vectors.",
            "",
            "(at items index)",
            "    Returns a borrow of the item at an index."
        ]
    );
}

#[test]
fn doc_prints_a_module_page_without_a_type_line() {
    let sandbox = Sandbox::admitted("doc_module_types")
        .with_file("geometry.knv", DOCUMENTED_GEOMETRY)
        .with_file("main.knv", GEOMETRY_ENTRY);
    let doc = sandbox.compiler(&["doc", "--types", "--file", "main.knv", "(module geometry)"]);
    assert_eq!(doc.assert_exit_code(0).stdout(), GEOMETRY_PAGE);
}

#[test]
fn doc_lists_the_exports_of_the_entry_module() {
    let sandbox = Sandbox::admitted("doc_entry_module").with_file("main.knv", DOCUMENTED_ENTRY);
    let doc = sandbox.compiler(&["doc", "--file", "main.knv", "(module main)"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "(module main)\n\nPrints an area.\n\n(defn main ())\n"
    );
}

#[test]
fn doc_keeps_the_page_of_a_binding_named_like_a_module() {
    let sandbox = Sandbox::admitted("doc_module_binding")
        .with_file("geometry.knv", DOCUMENTED_GEOMETRY)
        .with_file("main.knv", SHADOWING_GEOMETRY_ENTRY);
    let doc = sandbox.compiler(&["doc", "--file", "main.knv", "geometry"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "(def geometry)\n\nNo documentation.\n"
    );
}

#[test]
fn doc_reports_an_unknown_module_at_its_path_in_the_term() {
    let sandbox = Sandbox::admitted("doc_unknown_module");
    let doc = sandbox.compiler(&["doc", "(module nowhere)"]);
    assert!(
        doc.assert_exit_code(1)
            .stderr()
            .starts_with("error[L0204]: cannot find module `nowhere`\n --> <term>:1:9\n")
    );
}

#[test]
fn doc_finds_a_module_when_the_program_binds_the_name_module() {
    let sandbox = Sandbox::admitted("doc_module_bound_head")
        .with_file("geometry.knv", DOCUMENTED_GEOMETRY)
        .with_file("main.knv", MODULE_BINDING_ENTRY);
    let doc = sandbox.compiler(&["doc", "--file", "main.knv", "(module geometry)"]);
    assert_eq!(doc.assert_exit_code(0).stdout(), GEOMETRY_PAGE);
}

#[test]
fn doc_reports_a_term_that_is_no_name_or_module_as_a_program_error() {
    for term in ["(f x)", "5"] {
        let sandbox = Sandbox::admitted("doc_malformed_term");
        let doc = sandbox.compiler(&["doc", term]);
        assert!(
            doc.assert_exit_code(1).stderr().starts_with(
                "error[L0301]: a documentation lookup takes a name, a module or a listing\n"
            ),
            "{term}"
        );
    }
}
