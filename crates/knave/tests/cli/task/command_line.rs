use std::fs;

use knave::language::Language;

use crate::support::projects::{TASK_MODULE, TASK_PROJECT};
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

const MISNAMED_TASK: &str = "(deftask Tidy_up () (println \"x\"))\n";
const REPEATED_TASK: &str = "(deftask where () (println \"again\"))\n";
const FAILING_TASK: &str = "(deftask refuse () (err (str \"refused\")))\n";

#[test]
fn task_without_a_name_lists_the_tasks_with_their_parameters_and_summaries() {
    let listing = Sandbox::with_tasks("task_listing").compiler_in("src", &["task"]);
    assert_snapshot!(listing.assert_exit_code(0).stdout());
}

#[test]
fn task_binds_positional_arguments_flags_and_switches() {
    let sandbox = Sandbox::with_tasks("task_arguments");
    let given = sandbox.compiler(&["task", "greet", "ana", "--loud", "--times", "3"]);
    let defaulted = sandbox.compiler(&["task", "greet", "ana"]);
    assert_eq!(
        [
            given.assert_exit_code(0).stdout(),
            defaulted.assert_exit_code(0).stdout()
        ],
        ["hello ana 3 true\n", "hello ana 1 false\n"]
    );
}

#[test]
fn task_runs_at_the_project_root_from_a_subdirectory() {
    let sandbox = Sandbox::with_tasks("task_root");
    let root = fs::canonicalize(&sandbox.directory).expect("the sandbox has a canonical path");
    let task = sandbox.compiler_in("src", &["task", "where"]);
    assert_eq!(
        task.assert_exit_code(0).stdout(),
        format!("{}\n", root.display())
    );
}

#[test]
fn task_exits_with_the_tasks_exit_code() {
    let task = Sandbox::with_tasks("task_exit_code").compiler(&["task", "leave", "7"]);
    task.assert_exit_code(7);
}

#[test]
fn task_that_returns_an_err_fails_as_main_does() {
    let task = Sandbox::with_tasks("task_err")
        .with_file("tasks/failing.knv", FAILING_TASK)
        .compiler(&["task", "refuse"]);
    assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn task_command_line_errors_name_the_parameter_and_exit_two() {
    let sandbox = Sandbox::with_tasks("task_command_line_errors");
    let errors: Vec<String> = [
        vec!["task", "greet"],
        vec!["task", "greet", "ana", "bo"],
        vec!["task", "greet", "ana", "--shout"],
        vec!["task", "greet", "ana", "--times"],
        vec!["task", "greet", "ana", "--times", "many"],
        vec!["task", "count"],
    ]
    .iter()
    .map(|arguments| sandbox.compiler(arguments).assert_exit_code(2).stderr())
    .collect();
    assert_snapshot!(errors.join("---\n"));
}

#[test]
fn task_with_an_unknown_name_suggests_the_closest_task() {
    let task = Sandbox::with_tasks("task_unknown").compiler(&["task", "gret"]);
    assert_snapshot!(task.assert_exit_code(2).stderr());
}

#[test]
fn task_with_an_unknown_name_far_from_every_task_says_how_to_list_them() {
    let task = Sandbox::with_tasks("task_unknown_far").compiler(&["task", "deploy-everything"]);
    assert_snapshot!(task.assert_exit_code(2).stderr());
}

#[test]
fn task_in_a_project_without_tasks_directory_is_a_usage_error() {
    let task = Sandbox::admitted("task_no_directory")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .compiler(&["task"]);
    assert_snapshot!(task.assert_exit_code(2).stderr());
}

#[test]
fn task_outside_a_project_is_a_usage_error() {
    let task = Sandbox::admitted("task_outside_project").compiler(&["task", "greet"]);
    assert_snapshot!(task.assert_exit_code(2).stderr());
}

#[test]
fn task_with_a_name_that_is_not_kebab_case_is_an_error() {
    let task = Sandbox::with_tasks("task_misnamed")
        .with_file("tasks/misnamed.knv", MISNAMED_TASK)
        .compiler(&["task"]);
    assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn task_defined_twice_is_an_error() {
    let task = Sandbox::with_tasks("task_repeated")
        .with_file("tasks/repeated.knv", REPEATED_TASK)
        .compiler(&["task"]);
    assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn task_with_an_unknown_name_in_a_project_with_no_tasks_says_none_is_defined() {
    let task = Sandbox::admitted("task_none_defined")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("tasks/notes.knv", "(def note 1)\n")
        .compiler(&["task", "greet"]);
    assert_snapshot!(task.assert_exit_code(2).stderr());
}

#[test]
fn task_list_ends_each_line_and_prints_nothing_without_tasks() {
    let listing = Sandbox::with_tasks("task_listing_lines").compiler(&["task"]);
    let empty = Sandbox::admitted("task_listing_empty")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("tasks/notes.knv", "(def note 1)\n")
        .compiler(&["task"]);
    assert_eq!(
        [
            listing.assert_exit_code(0).stdout().lines().count(),
            empty.assert_exit_code(0).stdout().len()
        ],
        [6, 0]
    );
    assert!(
        listing
            .stdout()
            .ends_with("Prints the working directory.\n")
    );
}

#[test]
fn task_parses_flag_shapes_the_way_command_lines_write_them() {
    let sandbox = Sandbox::with_tasks("task_flag_shapes");
    let outcomes: Vec<String> = [
        vec!["task", "greet", "ana", "--times=3"],
        vec!["task", "greet", "ana", "--loud=true"],
        vec!["task", "greet", "--", "--ana"],
        vec!["task", "greet", "ana", "--times", "1", "--times", "2"],
        vec!["task", "greet", "--help"],
    ]
    .iter()
    .map(|arguments| {
        let outcome = sandbox.compiler(arguments);
        format!(
            "{:?}\n{}{}",
            outcome.output.status.code(),
            outcome.stdout(),
            outcome.stderr()
        )
    })
    .collect();
    assert_snapshot!(outcomes.join("---\n"));
}

#[test]
fn task_help_prints_the_usage_and_the_docstring() {
    let task =
        Sandbox::with_parameter_tasks("task_help_docstring").compiler(&["task", "told", "--help"]);
    assert_snapshot!(task.assert_exit_code(0).stdout());
}

#[test]
fn task_reports_a_switch_value_and_a_flag_without_value_clearly() {
    let sandbox = Sandbox::with_parameter_tasks("task_switch_and_flag_values");
    let switch_value = sandbox.compiler(&["task", "told", "bo", "--loud", "true"]);
    let flag_then_flag = sandbox.compiler(&["task", "told", "bo", "--times", "--loud"]);
    assert_snapshot!(format!(
        "{}---\n{}",
        switch_value.assert_exit_code(2).stderr(),
        flag_then_flag.assert_exit_code(2).stderr()
    ));
}

#[test]
fn task_help_keeps_the_docstring_indentation_relative_to_its_text() {
    let task = Sandbox::admitted("task_help_indentation")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file(
            "tasks/t.knv",
            "(deftask t ()\n  \"Runs it.\n\n  For example:\n\n      knave task t\"\n  (println \"t\"))\n",
        )
        .compiler(&["task", "t", "--help"]);
    assert_eq!(
        task.assert_exit_code(0).stdout(),
        "usage: t\n\nRuns it.\n\nFor example:\n\n    knave task t\n"
    );
}
