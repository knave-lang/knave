use knave::language::Language;

use crate::support::projects::DOCUMENTED_PROJECT;
use crate::support::sandbox::Sandbox;

const UNTYPED_SHAPES: &str = "(export point twice)\n\n(defstruct point \"A point.\" :x i64)\n\n(defrule twice \"Writes a form twice.\" ((x) (do x x)))\n";
const UNTYPED_SHAPES_PAGE: &str = "# shapes\n\n<a id=\"point\"></a>\n\n## `point`\n\n```knave\n(defstruct point)\n```\n\nA point.\n\n<a id=\"twice\"></a>\n\n## `twice`\n\n```knave\n(defrule twice)\n```\n\nWrites a form twice.\n";

#[test]
fn doc_write_shows_no_type_for_a_macro_or_a_struct() {
    let sandbox = Sandbox::with_documented_project("doc_write_untyped")
        .with_file("src/shapes.knv", UNTYPED_SHAPES);
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert_eq!(sandbox.contents("doc/shapes.md"), UNTYPED_SHAPES_PAGE);
}

#[test]
fn doc_write_gives_each_page_the_type_of_its_own_name() {
    let sandbox = Sandbox::admitted("doc_write_same_name")
        .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
        .with_file(
            "src/a.knv",
            "(export size)\n\n(defn size () \"Counts.\" 1)\n",
        )
        .with_file(
            "src/b.knv",
            "(export size)\n\n(defn size () \"Names.\" \"big\")\n",
        );
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert!(
        sandbox
            .contents("doc/a.md")
            .contains("\n\n(type size (fn () int))\n```")
    );
    assert!(
        sandbox
            .contents("doc/b.md")
            .contains("\n\n(type size (fn () str))\n```")
    );
}

#[test]
fn doc_write_shows_the_type_a_module_gives_its_own_name() {
    let sandbox = Sandbox::admitted("doc_write_own_type")
        .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
        .with_file(
            "src/main.knv",
            "(use geometry/area square-area)\n\n(defn main () (println (square-area 2)))\n",
        )
        .with_file(
            "src/geometry/area.knv",
            "(export square-area)\n\n(defn square-area (side) \"Squares a side.\" (* side side))\n",
        );
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert!(
        sandbox
            .contents("doc/geometry/area.md")
            .contains("\n\n(type square-area\n  (where ((a number)) (fn (a) a)))\n```")
    );
}

#[test]
fn doc_write_types_a_module_from_the_whole_program_when_its_own_check_fails() {
    let sandbox = Sandbox::admitted("doc_write_whole_program_type")
        .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
        .with_file("src/lib.knv", "(export nothing)\n\n(def nothing none)\n")
        .with_file("src/other.knv", "(export nobody)\n\n(def nobody none)\n")
        .with_file(
            "src/main.knv",
            "(use lib nothing)\n(use other nobody)\n\n(defn main ()\n  (println (unwrap-or nothing 3))\n  (println (unwrap-or nobody \"x\")))\n",
        );
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert!(
        sandbox
            .contents("doc/lib.md")
            .contains("\n(def nothing)\n\n(type nothing (option int))\n```")
    );
    assert!(
        sandbox
            .contents("doc/other.md")
            .contains("\n(def nobody)\n\n(type nobody (option str))\n```")
    );
}

#[test]
fn doc_write_refuses_a_fallback_type_that_only_a_module_outside_the_entry_program_fixes() {
    let sandbox = Sandbox::admitted("doc_write_fallback_outside_entry")
        .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
        .with_file("src/lib.knv", "(export nothing)\n(def nothing none)\n")
        .with_file(
            "src/main.knv",
            "(use lib nothing)\n(defn main () (println \"hi\"))\n",
        )
        .with_file(
            "src/extra.knv",
            "(use lib nothing)\n(export three)\n(defn three () (unwrap-or nothing 3))\n",
        );
    let write = sandbox.compiler(&["doc", "--write"]);
    let error = write.assert_exit_code(1).stderr();
    assert!(error.contains("error[L0407]"), "{error}");
    assert!(error.contains("src/lib.knv:2:14"), "{error}");
    assert!(!sandbox.directory.join("doc").exists());
}

#[test]
fn doc_write_falls_back_for_a_module_whose_exports_have_no_type() {
    let sandbox = Sandbox::admitted("doc_write_untyped_fallback")
        .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
        .with_file(
            "src/lib.knv",
            "(export get-nothing)\n(def nothing none)\n(defmacro get-nothing () (template nothing))\n",
        )
        .with_file(
            "src/main.knv",
            "(use lib get-nothing)\n(defn main () (println (unwrap-or (get-nothing) 3)))\n",
        );
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert!(
        sandbox
            .contents("doc/lib.md")
            .contains("(defmacro get-nothing ())")
    );
}

#[test]
fn doc_write_reports_the_error_that_fails_the_entry_program() {
    let sandbox = Sandbox::admitted("doc_write_failing_entry_program")
        .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
        .with_file("src/lib.knv", "(export nothing)\n(def nothing none)\n")
        .with_file(
            "src/main.knv",
            "(use lib nothing)\n\n(defn main ()\n  (println (+ 1 \"x\"))\n  (println (unwrap-or nothing 3)))\n",
        );
    let write = sandbox.compiler(&["doc", "--write"]);
    let error = write.assert_exit_code(1).stderr();
    assert!(error.contains("error[L0401]"), "{error}");
    assert!(error.contains("src/main.knv:4:17"), "{error}");
    assert!(!error.contains("L0407"), "{error}");
}

#[test]
fn doc_write_reports_an_entry_it_cannot_read() {
    let sandbox = Sandbox::admitted("doc_write_unreadable_entry")
        .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
        .with_file("src/lib.knv", "(export nothing)\n(def nothing none)\n")
        .with_file("src/main.knv/notes.txt", "");
    let write = sandbox.compiler(&["doc", "--write"]);
    let error = write.assert_exit_code(2).stderr();
    assert!(error.starts_with("error: cannot read `"), "{error}");
    assert!(error.contains("main.knv`"), "{error}");
    assert!(!error.contains("L0407"), "{error}");
}
