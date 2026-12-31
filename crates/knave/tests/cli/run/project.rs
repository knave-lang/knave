use knave::language::Language;

use crate::support::library_project::LibraryProject;
use crate::support::projects::{PROJECT, PROJECT_HELPER, PROJECT_SCRIPT};
use crate::support::sandbox::Sandbox;
use crate::support::shelf_library::{SHELF_LIBRARY, SHELF_PROJECT, SHELF_TASK};
use crate::support::snapshots::assert_snapshot;
use crate::support::written_lib::WrittenLib;

#[test]
fn run_finds_the_project_from_a_subdirectory() {
    let sandbox = Sandbox::admitted("project_run").with_project(PROJECT);
    let run = sandbox.compiler_in("src/text", &["run"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "hi!\n");
}

#[test]
fn run_in_a_project_with_only_dev_crates_builds_without_cargo() {
    let sandbox = Sandbox::admitted("crate_dev_only_run").with_fixture_tree("crates");
    let run = sandbox.compiler_in("dev-only-app", &["run"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "hi\n");
    assert!(
        !sandbox
            .directory
            .join("dev-only-app/target/knave/dev-only-app/Cargo.toml")
            .exists()
    );
}

#[test]
fn a_file_outside_the_source_root_resolves_use_from_its_directory() {
    let sandbox = Sandbox::admitted("project_script")
        .with_project(PROJECT)
        .with_file("tools/script.knv", PROJECT_SCRIPT)
        .with_file("tools/helper.knv", PROJECT_HELPER);
    let run = sandbox.compiler(&["run", "tools/script.knv"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "4\n");
}

#[test]
fn run_in_a_library_project_says_the_library_has_no_entry_to_run() {
    let run = LibraryProject::of("library_project_run", SHELF_LIBRARY).compiler(&["run"]);
    assert_snapshot!(run.assert_exit_code(2).stderr());
}

#[test]
fn run_in_a_project_of_tasks_says_the_project_has_no_entry_to_run() {
    let sandbox = Sandbox::admitted("project_of_tasks_run")
        .with_file(&Language::project_file_name(), SHELF_PROJECT)
        .with_file("tasks/stock.knv", SHELF_TASK);
    let run = sandbox.compiler(&["run"]);
    assert_snapshot!(run.assert_exit_code(2).stderr());
    assert!(!sandbox.directory.join("target").exists());
}

#[test]
fn run_with_a_written_lib_that_names_no_file_says_the_library_has_no_entry_to_run() {
    let sandbox = WrittenLib::missing("written_lib_run");
    let run = sandbox.compiler(&["run"]);
    assert_snapshot!(run.assert_exit_code(2).stderr());
    assert!(!sandbox.directory.join("target").exists());
}
