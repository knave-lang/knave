use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

const LATE_MISNAMED_TASK: &str = "(deftask tidy_up () (println \"x\"))\n";
const DOUBLE_DASHED_TASK: &str = "(deftask tidy--up () (println \"x\"))\n";
const FLAG_BEFORE_POSITIONAL_TASK: &str = "(deftask mix (:fast u16 who) (println who))\n";
const INFERRED_TASKS: &str = "(defn double ((port u16)) (* port 2))

(defn square (x) (* x x))

(deftask pinned (port) (println (double port)))

(deftask hail (who) (println who))

(deftask area (side) (println (square side)))
";
const SIGNATURE_LOOKUP: &str = "(use prelude/task task-signature)

(deftask known ((port u16) :times 2 :quiet false) (println port times quiet))

(deftask open (who) (println who))
";

#[test]
fn task_flag_takes_a_string_or_true_default() {
    let sandbox = Sandbox::with_tasks("task_true_default");
    let defaulted = sandbox.compiler(&["task", "clean-up2"]);
    let given = sandbox.compiler(&[
        "task",
        "clean-up2",
        "--label",
        "kitchen",
        "--shown",
        "false",
    ]);
    assert_eq!(
        [
            defaulted.assert_exit_code(0).stdout(),
            given.assert_exit_code(0).stdout()
        ],
        ["none true\n", "kitchen false\n"]
    );
}

#[test]
fn task_name_breaks_kebab_case_after_its_first_letter() {
    let sandbox = Sandbox::with_tasks("task_late_misnamed");
    let underscored = sandbox
        .with_file("tasks/misnamed.knv", LATE_MISNAMED_TASK)
        .compiler(&["task"]);
    let sandbox = Sandbox::with_tasks("task_double_dashed");
    let double_dashed = sandbox
        .with_file("tasks/misnamed.knv", DOUBLE_DASHED_TASK)
        .compiler(&["task"]);
    assert_eq!(
        [
            underscored.assert_exit_code(1).stderr().lines().next(),
            double_dashed.assert_exit_code(1).stderr().lines().next()
        ],
        [
            Some("error[L0357]: task name `tidy_up` is not kebab-case"),
            Some("error[L0357]: task name `tidy--up` is not kebab-case")
        ]
    );
}

#[test]
fn task_flag_without_type_or_default_is_required_beside_a_defaulted_flag() {
    let sandbox = Sandbox::with_tasks("task_flat_flags");
    let painted = sandbox.compiler(&["task", "paint", "--color", "teal"]);
    let missing = sandbox.compiler(&["task", "paint", "--coats", "3"]);
    assert_eq!(
        [
            painted.assert_exit_code(0).stdout(),
            missing.assert_exit_code(2).stderr()
        ],
        [
            "teal 3\n",
            "error: task `paint` needs `--color`\nusage: paint --color <color> [--coats 2]\n"
        ]
    );
}

#[test]
fn task_positional_parameter_after_a_flag_is_an_error() {
    let task = Sandbox::with_tasks("task_flag_before_positional")
        .with_file("tasks/mix.knv", FLAG_BEFORE_POSITIONAL_TASK)
        .compiler(&["task"]);
    assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn task_parameter_that_nothing_fixes_takes_a_string() {
    let task = Sandbox::with_tasks("task_open_parameter")
        .with_file("tasks/inferred.knv", INFERRED_TASKS)
        .compiler(&["task", "hail", "ana"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "ana\n");
}

#[test]
fn task_parameter_keeps_the_type_inference_gives_it() {
    let sandbox = Sandbox::with_tasks("task_pinned_parameter")
        .with_file("tasks/inferred.knv", INFERRED_TASKS);
    let doubled = sandbox.compiler(&["task", "pinned", "21"]);
    let too_big = sandbox.compiler(&["task", "pinned", "70000"]);
    assert_eq!(
        [
            doubled.assert_exit_code(0).stdout(),
            too_big.assert_exit_code(2).stderr()
        ],
        [
            "42\n",
            "error: task `pinned` cannot read `70000` as `<port>`\n"
        ]
    );
}

#[test]
fn task_parameter_whose_body_needs_more_than_a_string_is_a_type_error() {
    let task = Sandbox::with_tasks("task_bound_string")
        .with_file("tasks/inferred.knv", INFERRED_TASKS)
        .compiler(&["task", "area", "3"]);
    assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn task_signature_shows_each_task_type_as_inferred() {
    let sandbox =
        Sandbox::with_tasks("task_signature").with_file("tasks/lookup.knv", SIGNATURE_LOOKUP);
    let known = sandbox.compiler(&["eval", "tasks/lookup.knv", "(task-signature \"known\")"]);
    let open = sandbox.compiler(&["eval", "tasks/lookup.knv", "(task-signature \"open\")"]);
    assert_snapshot!(format!(
        "{}{}",
        known.assert_exit_code(0).stdout(),
        open.assert_exit_code(0).stdout()
    ));
}

#[test]
fn task_errors_point_at_the_parameter_or_the_task_never_at_generated_code() {
    let reports: Vec<String> = ["total", "hi", "add", "docless", "d", "area"]
        .iter()
        .map(|task| {
            Sandbox::with_one_task(&format!("task_located_{task}"), task)
                .compiler(&["task", task])
                .assert_exit_code(1)
                .stderr()
        })
        .collect();
    assert!(reports.iter().all(|report| !report.contains("<task")));
    assert_snapshot!(reports.join("---\n"));
}

#[test]
fn task_string_parameter_reaches_a_user_trait_that_string_implements() {
    let task =
        Sandbox::with_one_task("task_user_trait", "shout").compiler(&["task", "shout", "ana"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "ana!\n");
}

#[test]
fn task_open_parameter_that_the_task_borrows_takes_a_string() {
    let task =
        Sandbox::with_one_task("task_borrowed_open", "echo").compiler(&["task", "echo", "bo"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "bo\nbo\n");
}

#[test]
fn task_open_parameter_that_the_task_changes_takes_a_string() {
    let task =
        Sandbox::with_one_task("task_changed_open", "cheer").compiler(&["task", "cheer", "bo"]);
    let report = task.assert_exit_code(1).stderr();
    assert!(
        report.contains("L0514") && !report.contains("L0407"),
        "{report}"
    );
}

#[test]
fn task_open_parameter_beside_a_defaulted_flag_keeps_the_flag_a_number() {
    let task = Sandbox::with_one_task("task_open_beside_default", "mixed")
        .compiler(&["task", "mixed", "bo", "--times", "3"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "bo 4\n");
}

#[test]
fn task_open_parameter_beside_a_display_only_defaulted_flag_keeps_its_default_type() {
    let task =
        Sandbox::with_parameter_tasks("task_display_default").compiler(&["task", "shown", "bo"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "bo 2\n");
}

#[test]
fn task_open_parameter_beside_a_concrete_parameter_leaves_the_concrete_one_alone() {
    let task = Sandbox::with_parameter_tasks("task_concrete_beside_open")
        .compiler(&["task", "doubled", "bo", "21"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "bo 42\n");
}
