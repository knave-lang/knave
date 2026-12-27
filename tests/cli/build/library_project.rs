use knave::language::Language;

use crate::support::expected_diagnostics::{MISMATCHED_TYPES_ERROR, UNIMPLEMENTED_TRAIT_ERROR};
use crate::support::library_project::LibraryProject;
use crate::support::sandbox::Sandbox;
use crate::support::shelf_library::{
    MISTYPED_SHELF_ENTRY, MISTYPED_SHELF_LIBRARY, SHELF_ENTRY, SHELF_ENTRY_USING_LIBRARY,
    SHELF_LIBRARY,
};
use crate::support::written_lib::WrittenLib;

const SHELF_LIBRARY_WITH_A_PRIVATE_FUNCTION: &str = "(export shelve)\n\n(defn shelve (count) (twice count))\n\n(defn twice (count) (* 2 count))\n\n(defn spare () 1)\n";
const MISTYPED_PRIVATE_SHELF_LIBRARY: &str =
    "(export shelve)\n\n(defn shelve (count) (* 2 count))\n\n(defn spare () (+ 1 \"x\"))\n";
const PRINTING_SHELF_LIBRARY: &str = "(export main)\n\n(defn main () (println 1))\n";
const TESTED_SHELF_LIBRARY: &str = "(export check-shelf)\n\n(use prelude/test assert deftest run-tests)\n\n(deftest adds (assert (= (+ 1 1) 2)))\n\n(defn check-shelf () (run-tests))\n";
const TESTED_SHELF_LIBRARY_WITH_A_MAIN: &str = "(export main)\n\n(use prelude/test assert deftest run-tests)\n\n(deftest adds (assert (= (+ 1 1) 2)))\n\n(defn main () (run-tests))\n";
const GENERIC_SHELF_LIBRARY: &str = "(export keep)\n\n(defn keep (item) item)\n";

#[test]
fn build_in_a_library_project_builds_its_library_root_as_a_library_crate() {
    let sandbox = LibraryProject::of(
        "library_project_build",
        SHELF_LIBRARY_WITH_A_PRIVATE_FUNCTION,
    );
    sandbox.compiler(&["build"]).assert_exit_code(0);
    assert!(LibraryProject::built_library(&sandbox.directory, "shelf").is_file());
    let emitted = LibraryProject::emitted_library(&sandbox.directory, "shelf");
    assert!(emitted.contains("pub fn shelve("), "{emitted}");
    assert!(emitted.contains("\nfn spare()"), "{emitted}");
    assert!(!emitted.contains("fn main("), "{emitted}");
}

#[test]
fn build_in_a_library_project_builds_a_library_that_runs_its_tests() {
    let sandbox = LibraryProject::of("library_project_runs_tests", TESTED_SHELF_LIBRARY);
    LibraryProject::assert_holds_only_the_panic_message(&sandbox);
}

#[test]
fn build_in_a_library_project_builds_an_exported_main_that_runs_the_tests() {
    let sandbox = LibraryProject::of(
        "library_project_main_runs_tests",
        TESTED_SHELF_LIBRARY_WITH_A_MAIN,
    );
    LibraryProject::assert_holds_only_the_panic_message(&sandbox);
}

#[test]
fn build_reports_a_type_error_in_a_library_project_before_rustc() {
    let sandbox = LibraryProject::of("library_project_build_type_error", MISTYPED_SHELF_LIBRARY);
    let stderr = sandbox.compiler(&["build"]).assert_exit_code(1).stderr();
    assert!(stderr.contains(UNIMPLEMENTED_TRAIT_ERROR), "{stderr}");
    assert!(!LibraryProject::built_library(&sandbox.directory, "shelf").exists());
}

#[test]
fn build_covers_a_library_root_that_the_entry_never_uses() {
    let sandbox = LibraryProject::of("library_project_build_unused_root", MISTYPED_SHELF_LIBRARY)
        .with_file("src/main.knv", SHELF_ENTRY);
    let stderr = sandbox.compiler(&["build"]).assert_exit_code(1).stderr();
    assert!(stderr.contains(UNIMPLEMENTED_TRAIT_ERROR), "{stderr}");
    let shelf = sandbox.built_program(Sandbox::project_program("shelf"));
    assert_eq!(shelf.assert_exit_code(0).stdout(), "1\n");
}

#[test]
fn build_in_a_library_project_builds_a_library_root_that_the_entry_uses() {
    let sandbox = LibraryProject::of("library_project_build_used_root", SHELF_LIBRARY)
        .with_file("src/main.knv", SHELF_ENTRY_USING_LIBRARY);
    sandbox.compiler(&["build"]).assert_exit_code(0);
    assert!(LibraryProject::built_library(&sandbox.directory, "shelf").is_file());
    let shelf = sandbox.built_program(Sandbox::project_program("shelf"));
    assert_eq!(shelf.assert_exit_code(0).stdout(), "4\n");
}

#[test]
fn build_in_a_library_project_reports_an_uncalled_private_error_once() {
    let sandbox = LibraryProject::of(
        "library_project_build_uncalled_error",
        MISTYPED_PRIVATE_SHELF_LIBRARY,
    )
    .with_file("src/main.knv", SHELF_ENTRY_USING_LIBRARY);
    let stderr = sandbox.compiler(&["build"]).assert_exit_code(1).stderr();
    assert_eq!(
        stderr.matches(MISMATCHED_TYPES_ERROR).count(),
        1,
        "{stderr}"
    );
}

#[test]
fn build_in_a_library_project_reports_an_error_of_a_used_function_once() {
    let sandbox = LibraryProject::of("library_project_build_used_error", MISTYPED_SHELF_LIBRARY)
        .with_file("src/main.knv", SHELF_ENTRY_USING_LIBRARY);
    let stderr = sandbox.compiler(&["build"]).assert_exit_code(1).stderr();
    assert_eq!(
        stderr.matches(UNIMPLEMENTED_TRAIT_ERROR).count(),
        1,
        "{stderr}"
    );
}

#[test]
fn build_in_a_library_project_builds_the_library_after_a_failed_entry() {
    let sandbox = LibraryProject::of("library_project_build_failed_entry", SHELF_LIBRARY)
        .with_file("src/main.knv", MISTYPED_SHELF_ENTRY);
    let stderr = sandbox.compiler(&["build"]).assert_exit_code(1).stderr();
    assert!(stderr.contains(MISMATCHED_TYPES_ERROR), "{stderr}");
    assert!(LibraryProject::built_library(&sandbox.directory, "shelf").is_file());
}

#[test]
fn build_in_a_project_named_library_leaves_both_the_binary_and_the_library() {
    let sandbox = Sandbox::admitted("library_project_named_library")
        .with_file(&Language::project_file_name(), "(defproject library)\n")
        .with_file("src/lib.knv", SHELF_LIBRARY)
        .with_file("src/main.knv", SHELF_ENTRY);
    sandbox.compiler(&["build"]).assert_exit_code(0);
    assert!(LibraryProject::built_library(&sandbox.directory, "library").is_file());
    let binary = sandbox.built_program(Sandbox::project_program("library"));
    assert_eq!(binary.assert_exit_code(0).stdout(), "1\n");
}

#[test]
fn build_in_a_library_project_with_an_entry_writes_only_the_binary_to_the_output_path() {
    let sandbox = LibraryProject::of("library_project_build_entry_output", SHELF_LIBRARY)
        .with_file("src/main.knv", SHELF_ENTRY);
    sandbox
        .compiler(&["build", "-o", "shelf-binary"])
        .assert_exit_code(0);
    let shelf = sandbox.built_program("shelf-binary");
    assert_eq!(shelf.assert_exit_code(0).stdout(), "1\n");
    assert!(LibraryProject::built_library(&sandbox.directory, "shelf").is_file());
}

#[test]
fn build_in_a_library_project_with_a_written_entry_that_names_no_file_stays_an_error() {
    let build = Sandbox::admitted("library_project_build_missing_written_entry")
        .with_file(
            &Language::project_file_name(),
            "(defproject shelf :entry \"src/app.knv\")\n",
        )
        .with_file("src/lib.knv", SHELF_LIBRARY)
        .compiler(&["build"]);
    assert!(
        build
            .assert_exit_code(2)
            .stderr()
            .contains("cannot read `src/app.knv`")
    );
}

#[test]
fn build_with_a_written_lib_that_names_no_file_still_builds_the_entry() {
    let sandbox =
        WrittenLib::missing("written_lib_build_entry").with_file("src/main.knv", SHELF_ENTRY);
    let stderr = sandbox.compiler(&["build"]).assert_exit_code(2).stderr();
    assert!(stderr.contains(WrittenLib::UNREADABLE), "{stderr}");
    let shelf = sandbox.built_program(Sandbox::project_program("shelf"));
    assert_eq!(shelf.assert_exit_code(0).stdout(), "1\n");
}

#[test]
fn build_of_a_library_project_emits_only_what_it_reaches_of_a_listed_library() {
    let sandbox =
        Sandbox::admitted("library_project_build_lists_a_library").with_fixture_tree("libraries");
    sandbox
        .compiler_in("shelf-library", &["build"])
        .assert_exit_code(0);
    let library = sandbox.directory.join("shelf-library");
    assert!(LibraryProject::built_library(&library, "shelf-library").is_file());
    let emitted = LibraryProject::emitted_library(&library, "shelf-library");
    assert!(emitted.contains("pub fn label<"), "{emitted}");
    assert!(emitted.contains("pub fn shout<"), "{emitted}");
}

#[test]
fn build_of_a_library_project_with_crates_copies_its_library_out_of_cargo() {
    let sandbox = Sandbox::admitted("crate_library_build").with_fixture_tree("crates");
    sandbox
        .compiler_in("answer-library", &["build"])
        .assert_exit_code(0);
    let library = sandbox.directory.join("answer-library");
    assert!(LibraryProject::built_library(&library, "answer-library").is_file());
}

#[test]
fn build_of_a_library_project_writes_the_library_to_the_output_path() {
    let sandbox = LibraryProject::of("library_project_build_output", SHELF_LIBRARY);
    sandbox
        .compiler(&["build", "-o", "shelf.rlib"])
        .assert_exit_code(0);
    assert!(sandbox.directory.join("shelf.rlib").is_file());
}

#[test]
fn build_of_a_library_project_emits_an_unpinned_export_as_a_generic_function() {
    let sandbox = LibraryProject::of("library_project_build_generic", GENERIC_SHELF_LIBRARY);
    sandbox.compiler(&["build"]).assert_exit_code(0);
    let emitted = LibraryProject::emitted_library(&sandbox.directory, "shelf");
    assert!(
        emitted.contains("pub fn keep<A>(item: A) -> A"),
        "{emitted}"
    );
}

#[test]
fn build_of_a_library_project_starts_no_function_named_main() {
    let sandbox = LibraryProject::of("library_project_build_main", PRINTING_SHELF_LIBRARY);
    sandbox.compiler(&["build"]).assert_exit_code(0);
    let emitted = LibraryProject::emitted_library(&sandbox.directory, "shelf");
    assert!(emitted.contains("pub fn main()"), "{emitted}");
    assert!(
        !emitted.contains(LibraryProject::START_UP_CALL),
        "{emitted}"
    );
    assert!(!emitted.contains("PanicReport"), "{emitted}");
}
