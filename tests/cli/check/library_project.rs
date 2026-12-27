use knave::language::Language;

use crate::support::expected_diagnostics::{
    MISMATCHED_TYPES_ERROR, UNIMPLEMENTED_TRAIT_ERROR, UNREADABLE_ENTRY,
};
use crate::support::library_project::LibraryProject;
use crate::support::sandbox::Sandbox;
use crate::support::shelf_library::{
    MISTYPED_SHELF_ENTRY, MISTYPED_SHELF_LIBRARY, SHELF_ENTRY, SHELF_ENTRY_USING_LIBRARY,
    SHELF_LIBRARY,
};
use crate::support::snapshots::assert_snapshot;
use crate::support::written_lib::WrittenLib;

const LIBRARY_SHARING_A_FIELD_READ: &str = "(export count-of flag)

(defstruct (box a)
  :in a
  :k int)

(defn in-of (b) (:in b))

(defn boxed (s) (->box :in s :k 1))

(defn count-of ((s (vec int)))
  (len (in-of (boxed s))))

(defn flag () (in-of (boxed true)))
";

#[test]
fn check_and_lint_pass_in_a_library_project_that_type_checks() {
    let sandbox = LibraryProject::of("library_project_passes", SHELF_LIBRARY);
    sandbox.compiler(&["check"]).assert_exit_code(0);
    sandbox.compiler(&["lint"]).assert_exit_code(0);
}

#[test]
fn check_reports_a_type_error_in_a_library_project() {
    let check = LibraryProject::of("library_project_type_error", MISTYPED_SHELF_LIBRARY)
        .compiler(&["check"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn check_reports_a_borrow_of_a_temporary_that_a_library_emits() {
    let check = LibraryProject::of(
        "library_project_borrow_of_a_temporary",
        LIBRARY_SHARING_A_FIELD_READ,
    )
    .compiler(&["check"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn check_covers_a_library_project_root_that_the_entry_never_uses() {
    LibraryProject::of("library_project_unused_root", MISTYPED_SHELF_LIBRARY)
        .with_file("src/main.knv", SHELF_ENTRY)
        .compiler(&["check"])
        .assert_exit_code(1);
}

#[test]
fn check_reports_a_library_project_root_that_the_entry_uses_once() {
    let check = LibraryProject::of("library_project_used_root", MISTYPED_SHELF_LIBRARY)
        .with_file("src/main.knv", SHELF_ENTRY_USING_LIBRARY)
        .compiler(&["check"]);
    let stderr = check.assert_exit_code(1).stderr();
    assert_eq!(
        stderr.matches(UNIMPLEMENTED_TRAIT_ERROR).count(),
        1,
        "{stderr}"
    );
}

#[test]
fn check_starts_a_library_project_from_its_written_library_root() {
    let check = Sandbox::admitted("library_project_written_root")
        .with_file(
            &Language::project_file_name(),
            "(defproject shelf :lib \"src/shelf.knv\")\n",
        )
        .with_file("src/shelf.knv", MISTYPED_SHELF_LIBRARY)
        .compiler(&["check"]);
    assert!(check.assert_exit_code(1).stderr().contains("src/shelf.knv"));
}

#[test]
fn check_in_a_library_project_with_a_written_entry_that_names_no_file_stays_an_error() {
    let check = Sandbox::admitted("library_project_missing_written_entry")
        .with_file(
            &Language::project_file_name(),
            "(defproject shelf :entry \"src/app.knv\")\n",
        )
        .with_file("src/lib.knv", SHELF_LIBRARY)
        .compiler(&["check"]);
    assert_snapshot!(check.assert_exit_code(2).stderr());
}

#[test]
fn a_written_lib_that_names_no_file_fails_check_lint_and_build_once() {
    let sandbox = WrittenLib::missing("written_lib_missing");
    for command in ["check", "lint", "build"] {
        let stderr = sandbox.compiler(&[command]).assert_exit_code(2).stderr();
        assert_eq!(
            stderr.matches(WrittenLib::UNREADABLE).count(),
            1,
            "{command}: {stderr}"
        );
    }
}

#[test]
fn check_with_a_written_lib_that_names_no_file_still_checks_the_entry_first() {
    let check = WrittenLib::missing("written_lib_check_entry_first")
        .with_file("src/main.knv", MISTYPED_SHELF_ENTRY)
        .compiler(&["check"]);
    let stderr = check.assert_exit_code(1).stderr();
    let entry_error = stderr.find(MISMATCHED_TYPES_ERROR);
    let library_error = stderr.find(WrittenLib::UNREADABLE);
    assert!(
        entry_error.is_some() && entry_error < library_error,
        "{stderr}"
    );
}

#[test]
fn check_with_a_written_entry_and_a_written_lib_that_name_no_file_reports_both() {
    let check = Sandbox::admitted("written_lib_and_entry_missing")
        .with_file(
            &Language::project_file_name(),
            "(defproject shelf :entry \"src/app.knv\" :lib \"src/shelf.knv\")\n",
        )
        .compiler(&["check"]);
    let stderr = check.assert_exit_code(2).stderr();
    let entry_error = stderr.find("cannot read `src/app.knv`");
    let library_error = stderr.find(WrittenLib::UNREADABLE);
    assert!(
        entry_error.is_some() && entry_error < library_error,
        "{stderr}"
    );
}

#[test]
fn check_of_a_named_file_skips_the_library_project_root() {
    LibraryProject::of("library_project_named_file", MISTYPED_SHELF_LIBRARY)
        .with_file("src/main.knv", SHELF_ENTRY)
        .compiler(&["check", "src/main.knv"])
        .assert_exit_code(0);
}

#[test]
fn check_reads_a_library_project_root_that_is_the_entry_once() {
    let sandbox = Sandbox::admitted("library_project_root_is_entry")
        .with_file(
            &Language::project_file_name(),
            "(defproject shelf :lib \"src/main.knv\")\n",
        )
        .with_unreadable_entry();
    let check = sandbox.compiler(&["check"]);
    let check_errors = check.assert_exit_code(2).stderr();
    assert_eq!(
        check_errors.matches(UNREADABLE_ENTRY).count(),
        1,
        "{check_errors}"
    );
    let lint_errors = sandbox.compiler(&["lint"]).stderr();
    assert_eq!(
        lint_errors.matches(UNREADABLE_ENTRY).count(),
        1,
        "{lint_errors}"
    );
}
