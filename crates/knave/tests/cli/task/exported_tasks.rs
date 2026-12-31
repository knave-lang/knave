use crate::support::exporting_project::ExportingProject;
use crate::support::snapshots::assert_snapshot;

#[test]
fn an_exported_name_far_from_every_task_says_how_to_define_it() {
    let task = ExportingProject::of(
        "exported_task_far",
        "(defproject linter (exported-tasks release-everything))\n",
    )
    .compiler(&["task"]);
    assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn task_with_a_missing_export_fails_before_it_runs() {
    let task = ExportingProject::of(
        "task_missing_export",
        "(defproject linter (exported-tasks lnt))\n",
    )
    .compiler(&["task", "lint"]);
    let task = task.assert_exit_code(1);
    assert_eq!(
        (
            task.stdout().is_empty(),
            task.stderr().contains("error[L0367]")
        ),
        (true, true)
    );
}

#[test]
fn task_named_by_a_missing_export_stops_at_the_export() {
    let task = ExportingProject::of(
        "task_named_by_missing_export",
        "(defproject linter (exported-tasks lnt))\n",
    )
    .compiler(&["task", "lnt"]);
    assert_snapshot!(task.assert_exit_code(1).stderr());
}
