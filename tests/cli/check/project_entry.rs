use knave::language::Language;

use crate::support::exporting_project::ExportingProject;
use crate::support::projects::{MISTYPED_TASK, TASK_PROJECT};
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

#[test]
fn check_without_an_unwritten_entry_checks_the_tasks_alone() {
    let check = ExportingProject::of("tasks_without_entry", TASK_PROJECT)
        .with_file("tasks/broken.knv", MISTYPED_TASK)
        .compiler(&["check"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn check_with_a_written_entry_that_names_no_file_stays_an_error() {
    let check = ExportingProject::of(
        "tasks_with_missing_written_entry",
        "(defproject linter :entry \"src/app.knv\")\n",
    )
    .compiler(&["check"]);
    assert_snapshot!(check.assert_exit_code(2).stderr());
}

#[test]
fn check_without_an_entry_or_tasks_stays_an_error() {
    let check = Sandbox::admitted("no_entry_no_tasks")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .compiler(&["check"]);
    assert_snapshot!(check.assert_exit_code(2).stderr());
}
