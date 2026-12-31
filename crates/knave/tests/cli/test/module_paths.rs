use knave::language::Language;

use crate::support::projects::{PROJECT, PROJECT_MARKS};
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

const DOTTED_MARKS_TEST: &str = "(use ../src/text/marks bang)\n\n(use prelude/test assert deftest)\n\n(deftest bangs (assert (= bang \"!\")))\n";

#[test]
fn test_using_a_source_module_through_a_parent_part_is_told_its_module_path() {
    let sandbox = Sandbox::admitted("test_dotted_source_module")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file("src/text/marks.knv", PROJECT_MARKS)
        .with_file("tests/marks.knv", DOTTED_MARKS_TEST);
    let test = sandbox.compiler(&["test", "tests"]);
    assert_snapshot!(test.assert_exit_code(1).stderr());
}

#[test]
fn test_using_a_hidden_source_module_through_a_parent_part_is_told_the_file_exists() {
    let sandbox = Sandbox::admitted("test_dotted_hidden_source_module")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file("src/text/marks.knv", PROJECT_MARKS)
        .with_file("tests/text/marks.knv", PROJECT_MARKS)
        .with_file("tests/marks.knv", DOTTED_MARKS_TEST);
    let test = sandbox.compiler(&["test", "tests/marks.knv"]);
    assert_snapshot!(test.assert_exit_code(1).stderr());
}

#[test]
fn test_of_the_project_using_a_source_module_through_its_folder_is_told_its_module_path() {
    let sandbox = Sandbox::admitted("test_project_dotted_source")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file("src/text/marks.knv", PROJECT_MARKS)
        .with_file(
            "tests/marks.knv",
            "(use ./src/text/marks bang)\n\n(use prelude/test assert deftest)\n\n(deftest bangs (assert (= bang \"!\")))\n",
        );
    let test = sandbox.compiler(&["test", "."]);
    assert_snapshot!(test.assert_exit_code(1).stderr());
}

#[test]
fn test_in_a_root_entry_project_using_a_folder_named_like_a_library_is_told_its_path() {
    let sandbox = Sandbox::admitted("test_root_entry_library_folder")
        .with_file(
            &format!("app/{}", Language::project_file_name()),
            "(defproject app :entry \"main.knv\" (libraries (shapes :path \"../shapes\")))\n",
        )
        .with_file(
            "app/main.knv",
            "(use shapes area)\n\n(defn main () (println (area 2)))\n",
        )
        .with_file("app/tests/shapes/helpers.knv", "(export side)\n\n(def side 4)\n")
        .with_file(
            "app/tests/a.knv",
            "(use ./shapes/helpers side)\n\n(use prelude/test assert deftest)\n\n(deftest sides (assert (= side 4)))\n",
        )
        .with_file(
            &format!("shapes/{}", Language::project_file_name()),
            "(defproject shapes)\n",
        )
        .with_file(
            "shapes/src/lib.knv",
            "(export area)\n\n(defn area (side) (* side side))\n",
        );
    let test = sandbox.compiler_in("app", &["test", "tests"]);
    assert_snapshot!(test.assert_exit_code(1).stderr());
}
