use knave::language::Language;

use crate::support::projects::{TASK_MODULE, TASK_PROJECT};
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

const CYCLE_FIRST_TASK: &str = "(use second)\n\n(deftask first () (println 1))\n";
const CYCLE_SECOND_TASK: &str = "(use first)\n\n(deftask second () (println 2))\n";
const CRATE_TASK: &str = "(def answer
  (rust \"answer::answer()\" (fn () i64)))

(deftask show (:offset i64 2)
  (println (+ (answer) offset)))
";
const STRAY_TASK_MODULE: &str = "(export x)\n\n(def x 1)\n\n(deftask sneaky () (println \"s\"))\n";
const STRAY_TASK_USER: &str = "(use stray x)\n\n(deftask t () (println x))\n";
const OWN_DEFINE_TASK: &str = "(defn define-task (x) (+ x 1))

(deftask one () (println (define-task 1)))

(deftask two () (println (define-task 2)))
";

#[test]
fn task_modules_that_import_each_other_name_the_tasks_entry_in_the_cycle() {
    let task = Sandbox::with_tasks("task_cycle")
        .with_file("tasks/first.knv", CYCLE_FIRST_TASK)
        .with_file("tasks/second.knv", CYCLE_SECOND_TASK)
        .compiler(&["task"]);
    assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn task_in_a_project_with_crates_builds_through_cargo_beside_the_program() {
    let sandbox = Sandbox::admitted("crate_task")
        .with_fixture_tree("crates")
        .with_file("app/tasks/show.knv", CRATE_TASK);
    let task = sandbox.compiler_in("app", &["task", "show"]);
    let run = sandbox.compiler_in("app", &["run"]);
    assert_eq!(
        [
            task.assert_exit_code(0).stdout(),
            run.assert_exit_code(0).stdout()
        ],
        ["44\n", "42\n"]
    );
}

#[test]
fn task_cannot_reach_tests_when_the_entry_sits_at_the_root() {
    let sandbox = Sandbox::admitted("task_root_entry")
        .with_file(
            &Language::project_file_name(),
            "(defproject rootreach :entry \"main.knv\")\n",
        )
        .with_file(
            "main.knv",
            "(export shout)\n\n(def shout \"hey\")\n\n(defn main () (println shout))\n",
        )
        .with_file(
            "tests/support.knv",
            "(export helper)\n\n(defn helper () (println \"t\"))\n",
        )
        .with_file(
            "tasks/u.knv",
            "(use main shout)\n\n(deftask u () (println shout))\n",
        );
    let root_module = sandbox.compiler(&["task", "u"]);
    let tests_module = sandbox
        .with_file(
            "tasks/t.knv",
            "(use tests/support helper)\n\n(deftask t () (helper))\n",
        )
        .compiler(&["task", "t"]);
    assert_eq!(root_module.assert_exit_code(0).stdout(), "hey\n");
    assert_snapshot!(tests_module.assert_exit_code(1).stderr());
}

#[test]
fn task_refuses_a_task_file_that_takes_a_library_module_path() {
    let sandbox = Sandbox::admitted("task_library_module_paths")
        .with_fixture_tree("libraries")
        .with_file(
            "tested-app/tasks/hints.knv",
            "(deftask from-hints () (println \"ran\"))\n",
        );
    let task = sandbox.compiler_in("tested-app", &["task"]);
    assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn task_refuses_a_task_file_that_takes_a_compiler_module_path() {
    let task = Sandbox::with_tasks("task_compiler_module_paths")
        .with_file(
            "tasks/kernel.knv",
            "(deftask from-kernel () (println \"ran\"))\n",
        )
        .with_file(
            "tasks/prelude.knv",
            "(deftask from-prelude () (println \"ran\"))\n",
        )
        .compiler(&["task"]);
    assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn task_deftask_outside_tasks_is_an_error_at_the_form() {
    let task = Sandbox::with_tasks("task_stray")
        .with_file("src/stray.knv", STRAY_TASK_MODULE)
        .with_file("tasks/stray-user.knv", STRAY_TASK_USER)
        .compiler(&["task"]);
    assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn task_without_tasks_directory_names_it_relative_from_a_subdirectory() {
    let task = Sandbox::admitted("task_no_directory_subdirectory")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .compiler_in("src", &["task"]);
    assert_snapshot!(task.assert_exit_code(2).stderr());
}

#[test]
fn task_file_needs_no_import_of_deftask() {
    let task = Sandbox::admitted("task_no_import")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file(
            "tasks/plain.knv",
            "(deftask plain () (println \"plain\"))\n",
        )
        .compiler(&["task", "plain"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "plain\n");
}

#[test]
fn task_expansion_leaves_the_name_define_task_to_the_program() {
    let sandbox = Sandbox::admitted("task_own_define_task")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("tasks/own.knv", OWN_DEFINE_TASK);
    let own = sandbox.compiler(&["task", "two"]);
    let unbound = sandbox
        .with_file(
            "tasks/bare.knv",
            "(deftask three () (println (define-task 3)))\n",
        )
        .compiler(&["task", "three"]);
    assert_eq!(own.assert_exit_code(0).stdout(), "3\n");
    assert!(
        unbound
            .assert_exit_code(1)
            .stderr()
            .starts_with("error[L0201]: cannot find `define-task` in this scope")
    );
}

#[test]
fn emitted_task_program() {
    let sandbox = Sandbox::with_tasks("emitted_task_program");
    sandbox
        .compiler(&["task", "greet", "ana"])
        .assert_exit_code(0);
    let program = sandbox.contents("target/knave/chores/tasks/greet/main.rs");
    assert_snapshot!(program);
}

#[test]
fn task_name_may_hold_a_word_that_starts_with_a_digit() {
    let task = Sandbox::with_parameter_tasks("task_digit_word").compiler(&["task", "build-2024"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "built\n");
}

#[test]
fn task_with_an_open_error_type_is_refused_at_its_name_under_task_and_check() {
    let sandbox = Sandbox::admitted("task_open_error")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("tasks/k.knv", "(deftask k () (ok (do)))\n");
    let task = sandbox
        .compiler(&["task", "k"])
        .assert_exit_code(1)
        .stderr();
    let check = sandbox.compiler(&["check"]).assert_exit_code(1).stderr();
    assert_eq!(task, check);
    assert_snapshot!(task);
}

#[test]
fn task_with_a_nested_open_result_type_is_refused_at_its_name_under_task_and_check() {
    let sandbox = Sandbox::admitted("task_nested_open_result")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file(
            "tasks/k.knv",
            "(deftask failing () (if true (ok (do)) (err (vec))))\n\n(deftask listing () (if true (ok (vec)) (err \"x\")))\n",
        );
    let task = ["failing", "listing"]
        .map(|name| {
            sandbox
                .compiler(&["task", name])
                .assert_exit_code(1)
                .stderr()
        })
        .join("\n");
    let check = sandbox.compiler(&["check"]).assert_exit_code(1).stderr();
    assert_eq!(task, check);
    assert_snapshot!(task);
}

#[test]
fn task_result_that_holds_a_parameter_given_a_string_runs_under_task_and_check() {
    let sandbox = Sandbox::admitted("task_result_holds_parameter")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file(
            "tasks/k.knv",
            "(deftask compare (n)\n  (match (parse \"x\")\n    ((ok v) (do (println (= v n)) (ok (do))))\n    ((err e) (err e))))\n",
        );
    sandbox.compiler(&["check"]).assert_exit_code(0);
    let task = sandbox.compiler(&["task", "compare", "x"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "true\n");
}

#[test]
fn task_definition_errors_have_their_own_codes() {
    let reports: Vec<String> = [
        ("help_flag", "(deftask hv (:help \"x\") (println help))\n"),
        ("docless", "(deftask docless () \"only a docstring\")\n"),
    ]
    .iter()
    .map(|(name, source)| {
        Sandbox::admitted(&format!("task_definition_{name}"))
            .with_file(&Language::project_file_name(), TASK_PROJECT)
            .with_file("src/main.knv", TASK_MODULE)
            .with_file("tasks/t.knv", source)
            .compiler(&["task"])
            .assert_exit_code(1)
            .stderr()
    })
    .collect();
    assert_snapshot!(reports.join("---\n"));
}

#[test]
fn task_file_may_still_import_deftask_from_prelude_task() {
    let task = Sandbox::admitted("task_explicit_import")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file(
            "tasks/t.knv",
            "(use prelude/task deftask)\n\n(deftask t () (println \"t\"))\n",
        )
        .compiler(&["task", "t"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "t\n");
}

#[test]
fn task_cannot_reach_another_task_module_through_the_source_root() {
    let reports: Vec<String> = [false, true]
        .iter()
        .map(|with_tests| {
            let sandbox = Sandbox::admitted(&format!("task_through_source_root_{with_tests}"))
                .with_file(
                    &Language::project_file_name(),
                    "(defproject rootent :entry \"main.knv\")\n",
                )
                .with_file("main.knv", "(defn main () (println \"m\"))\n")
                .with_file("tasks/util.knv", "(export h)\n\n(def h \"h\")\n")
                .with_file(
                    "tasks/t.knv",
                    "(use tasks/util h)\n\n(deftask t () (println h))\n",
                );
            let sandbox = if *with_tests {
                sandbox.with_file("tests/kept.knv", "(def kept 1)\n")
            } else {
                sandbox
            };
            sandbox
                .compiler(&["task", "t"])
                .assert_exit_code(1)
                .stderr()
        })
        .collect();
    assert_eq!(reports[0], reports[1]);
    assert_snapshot!(reports[0]);
}

#[test]
fn task_with_a_bounded_open_success_is_refused_at_its_name() {
    let task = Sandbox::admitted("task_bounded_success")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file(
            "tasks/p.knv",
            "(deftask p ()\n  (let-try (x (parse \"1\"))\n    (ok x)))\n",
        )
        .compiler(&["task", "p"]);
    assert_snapshot!(task.assert_exit_code(1).stderr());
}
