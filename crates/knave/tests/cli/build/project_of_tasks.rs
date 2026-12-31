use knave::language::Language;

use crate::support::projects::MISTYPED_TASK;
use crate::support::sandbox::Sandbox;
use crate::support::shelf_library::{SHELF_PROJECT, SHELF_TASK};
use crate::support::snapshots::assert_snapshot;

struct ProjectOfTasks;

impl ProjectOfTasks {
    const NOTHING_TO_BUILD: &str = "nothing to build: the project has no entry and no library root";

    fn assert_nothing_to_build(sandbox: &Sandbox) {
        let stderr = sandbox.compiler(&["build"]).assert_exit_code(0).stderr();
        assert_eq!(
            stderr.matches(Self::NOTHING_TO_BUILD).count(),
            1,
            "{stderr}"
        );
        assert!(
            !sandbox
                .directory
                .join("target")
                .join(Language::NAME)
                .exists()
        );
    }
}

#[test]
fn build_in_a_project_of_tasks_alone_has_nothing_to_build() {
    let sandbox = Sandbox::admitted("project_of_tasks_build")
        .with_file(&Language::project_file_name(), SHELF_PROJECT)
        .with_file("tasks/stock.knv", SHELF_TASK);
    ProjectOfTasks::assert_nothing_to_build(&sandbox);
}

#[test]
fn build_in_a_project_of_tasks_that_only_exports_tasks_has_nothing_to_build() {
    let sandbox = Sandbox::admitted("project_of_tasks_build_exported").with_file(
        &Language::project_file_name(),
        "(defproject shelf (exported-tasks stock))\n",
    );
    ProjectOfTasks::assert_nothing_to_build(&sandbox);
}

#[test]
fn build_in_a_project_of_tasks_reads_no_task() {
    let sandbox = Sandbox::admitted("project_of_tasks_build_broken_task")
        .with_file(&Language::project_file_name(), SHELF_PROJECT)
        .with_file("tasks/sum.knv", MISTYPED_TASK);
    ProjectOfTasks::assert_nothing_to_build(&sandbox);
}

#[test]
fn build_without_a_program_names_what_a_project_of_tasks_would_need() {
    let build = Sandbox::admitted("project_of_tasks_build_nothing")
        .with_file(&Language::project_file_name(), SHELF_PROJECT)
        .compiler(&["build"]);
    assert_snapshot!(build.assert_exit_code(2).stderr());
}

#[test]
fn build_in_a_project_of_tasks_with_a_written_entry_that_names_no_file_stays_an_error() {
    let build = Sandbox::admitted("project_of_tasks_build_missing_written_entry")
        .with_file(
            &Language::project_file_name(),
            "(defproject shelf :entry \"src/app.knv\")\n",
        )
        .with_file("tasks/stock.knv", SHELF_TASK)
        .compiler(&["build"]);
    let stderr = build.assert_exit_code(2).stderr();
    assert!(stderr.contains("cannot read `src/app.knv`"), "{stderr}");
}
