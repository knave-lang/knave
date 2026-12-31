use knave::language::Language;

use crate::support::exporting_project::ExportingProject;
use crate::support::programs::SECOND_TRAIT_PATH;
use crate::support::projects::{MISTYPED_TASK, TASK_PROJECT};
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

#[test]
fn a_project_checks_the_tasks_its_section_exports() {
    let sandbox = ExportingProject::of(
        "exported_task_checks",
        "(defproject linter (exported-tasks lint))\n",
    );
    sandbox.compiler(&["check"]).assert_exit_code(0);
    let listing = sandbox.compiler(&["task"]);
    assert_eq!(listing.assert_exit_code(0).stdout(), "lint\n");
}

#[test]
fn an_exported_name_close_to_a_task_suggests_the_task() {
    let check = ExportingProject::of(
        "exported_task_misspelled",
        "(defproject linter (exported-tasks lnt))\n",
    )
    .compiler(&["check"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn a_task_warning_prints_beside_a_missing_exported_name() {
    let stderr = ExportingProject::of(
        "exported_task_missing_with_warning",
        "(defproject linter (exported-tasks lnt))\n",
    )
    .with_file(
        "tasks/shows.knv",
        &format!("{SECOND_TRAIT_PATH}\n(deftask show () (println 1))\n"),
    )
    .compiler(&["check"])
    .assert_exit_code(1)
    .stderr();
    assert!(stderr.contains("error[L0367]"), "{stderr}");
    assert_eq!(stderr.matches("warning[L0217]").count(), 1, "{stderr}");
}

#[test]
fn an_exporting_project_without_tasks_reports_each_name() {
    let sandbox = Sandbox::admitted("exported_tasks_without_tasks").with_file(
        &Language::project_file_name(),
        "(defproject linter (exported-tasks lint fix))\n",
    );
    let check = sandbox.compiler(&["check"]).assert_exit_code(1).stderr();
    let task = sandbox.compiler(&["task"]).assert_exit_code(1).stderr();
    assert_eq!(check, task);
    assert_snapshot!(check);
}

#[test]
fn every_missing_exported_name_is_reported_beside_the_tasks_errors() {
    let check = ExportingProject::of(
        "exported_tasks_missing_with_errors",
        "(defproject linter (exported-tasks lnt release-all))\n",
    )
    .with_file("tasks/broken.knv", MISTYPED_TASK)
    .compiler(&["check"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn an_empty_exported_tasks_section_counts_as_tasks() {
    let sandbox = Sandbox::admitted("exported_tasks_empty").with_file(
        &Language::project_file_name(),
        "(defproject linter (exported-tasks))\n",
    );
    sandbox.compiler(&["check"]).assert_exit_code(0);
    let listing = sandbox.compiler(&["task"]);
    assert_eq!(listing.assert_exit_code(0).stdout(), "");
}

#[test]
fn a_tasks_file_in_an_exporting_project_is_an_absent_folder() {
    let check = Sandbox::admitted("exported_tasks_tasks_file")
        .with_file(
            &Language::project_file_name(),
            "(defproject linter (exported-tasks lint))\n",
        )
        .with_file("tasks", "not a folder\n")
        .compiler(&["check"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn an_exported_entry_that_is_no_name_is_an_unexpected_form() {
    let check = ExportingProject::of(
        "exported_task_string",
        "(defproject linter (exported-tasks \"lint\"))\n",
    )
    .compiler(&["check"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn an_exported_name_listed_twice_is_a_duplicate_entry() {
    let check = ExportingProject::of(
        "exported_task_twice",
        "(defproject linter (exported-tasks lint lint))\n",
    )
    .compiler(&["check"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn a_program_that_calls_the_exported_tasks_section_is_an_error() {
    let check = Sandbox::admitted("exported_tasks_in_program")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file(
            "src/main.knv",
            "(use prelude/project-file exported-tasks)\n\n(exported-tasks lint)\n\n(defn main () (println 1))\n",
        )
        .compiler(&["check"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}
