use std::fs;

use knave::language::Language;

use crate::support::lending_libraries::LendingLibraries;
use crate::support::programs::SECOND_TRAIT_PATH;
use crate::support::projects::{MISTYPED_TASK, PROJECT, TASK_MODULE, TASK_PROJECT};
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

const OPEN_LOCAL: &str = "(defn main ()\n  (local x (parse \"1\"))\n  (println \"ok\"))\n";
const SHARED_BROKEN: &str = "(export helper)\n\n(defn helper () (println (+ 1 \"x\")))\n";

#[test]
fn check_and_lint_check_each_lending_librarys_tasks() {
    let sandbox = LendingLibraries::both("library_task_check")
        .with_file(
            "other/project.knv",
            "(defproject other (exported-tasks chek))\n",
        )
        .with_file("app/src/main.knv", "(defn main () (println \"app\"))\n");
    let check = sandbox.compiler_in("app", &["check"]);
    let lint = sandbox.compiler_in("app", &["lint"]);
    let check = check.assert_exit_code(1).stderr();
    let lint = lint.assert_exit_code(1).stderr();
    assert_eq!(check, lint);
    assert!(
        check.contains("note: library `other` exports this name"),
        "{check}"
    );
}

#[test]
fn check_of_a_task_file_skips_lenders() {
    LendingLibraries::both("library_task_check_of_a_file")
        .with_file(
            "other/project.knv",
            "(defproject other (exported-tasks chek))\n",
        )
        .with_file(
            "app/tasks/own.knv",
            "(deftask deploy () (println \"deploying\"))\n",
        )
        .compiler_in("app", &["check", "tasks/own.knv"])
        .assert_exit_code(0);
}

#[test]
fn check_applies_no_lending_librarys_lint_levels() {
    LendingLibraries::lint_only("library_task_check_levels")
        .with_file("app/src/main.knv", "(defn main () (println \"app\"))\n")
        .compiler_in("app", &["check"])
        .assert_exit_code(0);
}

#[test]
fn a_git_librarys_task_program_keeps_its_checkout_bounds() {
    let sandbox = Sandbox::admitted("library_task_linked_module")
        .with_file("outside/secret.knv", "not = a module of the library\n")
        .with_file(
            "leaky-source/project.knv",
            "(defproject leaky (exported-tasks peek))\n",
        )
        .with_file(
            "leaky-source/tasks/peek.knv",
            "(use secret)\n\n(deftask peek () (println \"peeking\"))\n",
        );
    fs::create_dir_all(sandbox.directory.join("leaky-source/src"))
        .expect("the sandbox is writable");
    std::os::unix::fs::symlink(
        sandbox.directory.join("outside/secret.knv"),
        sandbox.directory.join("leaky-source/src/secret.knv"),
    )
    .expect("the sandbox accepts symbolic links");
    sandbox.git("leaky-source", &["init", "--quiet"]);
    sandbox.git("leaky-source", &["add", "--all"]);
    sandbox.git(
        "leaky-source",
        &["commit", "--quiet", "--message", "Add the library"],
    );
    let commit = sandbox.git("leaky-source", &["rev-parse", "HEAD"]);
    sandbox.git(
        ".",
        &["clone", "--quiet", "--bare", "leaky-source", "leaky.git"],
    );
    let sandbox = sandbox
        .with_file(
            "app/project.knv",
            &format!(
                "(defproject app (libraries (leaky :git \"../leaky.git\" :rev \"{commit}\")))\n"
            ),
        )
        .with_file("app/src/main.knv", "(defn main () (println \"app\"))\n");
    let check = sandbox.compiler_in("app", &["check"]);
    let stderr = check.assert_exit_code(1).stderr();
    assert!(!stderr.contains("not = a module"), "{stderr}");
    assert_snapshot!(sandbox.masked(&stderr).replace(&commit, "<commit>"));
}

#[test]
fn an_error_in_a_module_shared_with_a_librarys_task_prints_once() {
    let check = LendingLibraries::lint_only("library_task_shared_error")
        .with_file("lint/src/util.knv", "(export suffix)\n\n(def suffix (+ 1 \" done\"))\n")
        .with_file(
            "lint/tasks/check.knv",
            "(use util suffix)\n\n(deftask check () (println suffix))\n\n(deftask where () (println \"here\"))\n",
        )
        .with_file(
            "app/src/main.knv",
            "(use lint/util suffix)\n\n(defn main () (println suffix))\n",
        )
        .compiler_in("app", &["check"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn check_without_a_file_checks_every_task() {
    let sandbox = Sandbox::with_tasks("check_tasks");
    let clean = sandbox.compiler(&["check"]);
    clean.assert_exit_code(0);
    let mistyped = sandbox
        .with_file("tasks/mistyped.knv", MISTYPED_TASK)
        .compiler(&["check"]);
    assert_snapshot!(mistyped.assert_exit_code(1).stderr());
}

#[test]
fn check_of_a_named_file_skips_the_project_tasks() {
    let check = Sandbox::with_tasks("check_named_file_skips_tasks")
        .with_file("tasks/mistyped.knv", MISTYPED_TASK)
        .compiler(&["check", "src/main.knv"]);
    check.assert_exit_code(0);
}

#[test]
fn check_of_a_task_file_resolves_use_from_the_source_root() {
    let check = Sandbox::with_tasks("check_task_file").compiler(&["check", "tasks/chores.knv"]);
    check.assert_exit_code(0);
}

#[test]
fn check_without_a_file_in_a_project_without_tasks_checks_the_entry() {
    let check = Sandbox::admitted("check_no_tasks_directory")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .compiler(&["check"]);
    check.assert_silent_success();
}

#[test]
fn check_keeps_an_open_local_outside_tasks_an_error() {
    let check = Sandbox::admitted("open_local")
        .with_file("open.knv", OPEN_LOCAL)
        .compiler(&["check", "open.knv"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn check_without_a_file_rejects_what_task_rejects() {
    let check = Sandbox::with_one_task("check_rejects_task", "add").compiler(&["check"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn check_without_a_file_reports_an_error_shared_by_entry_and_task_once() {
    let check = Sandbox::admitted("check_shared_error")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/shared.knv", SHARED_BROKEN)
        .with_file(
            "src/main.knv",
            "(use shared helper)\n\n(defn main () (helper))\n",
        )
        .with_file(
            "tasks/t.knv",
            "(use shared helper)\n\n(deftask t () (helper))\n",
        )
        .compiler(&["check"]);
    assert_eq!(
        check
            .assert_exit_code(1)
            .stderr()
            .matches("mismatched types")
            .count(),
        1
    );
}

#[test]
fn check_of_a_task_file_reports_a_task_defined_twice() {
    let check = Sandbox::with_tasks("check_task_file_duplicate")
        .with_file(
            "tasks/twice.knv",
            "(deftask serve () (println \"a\"))\n(deftask serve () (println \"b\"))\n",
        )
        .compiler(&["check", "tasks/twice.knv"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn check_refuses_a_task_file_that_takes_a_library_module_path() {
    let sandbox = Sandbox::admitted("check_task_library_module_paths")
        .with_fixture_tree("libraries")
        .with_file(
            "tested-app/tasks/hints.knv",
            "(deftask from-hints () (println \"ran\"))\n",
        );
    let check = sandbox.compiler_in("tested-app", &["check"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn check_without_a_file_accepts_a_task_that_only_fails() {
    let sandbox = Sandbox::with_parameter_tasks("check_only_fails");
    sandbox.compiler(&["check"]).assert_exit_code(0);
    let task = sandbox.compiler(&["task", "fails"]);
    assert_eq!(task.assert_exit_code(1).stderr(), "boom\n");
}

#[test]
fn deftask_in_an_entry_module_is_an_error_under_run_and_check() {
    let sandbox = Sandbox::admitted("deftask_in_main")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file(
            "src/main.knv",
            "(deftask hidden () (println \"h\"))\n\n(defn main () (println \"m\"))\n",
        );
    let check = sandbox.compiler(&["check"]).assert_exit_code(1).stderr();
    let run = sandbox.compiler(&["run"]).assert_exit_code(1).stderr();
    assert_eq!(check, run);
    assert_snapshot!(check);
}

#[test]
fn check_separates_a_task_warning_from_an_entry_warning() {
    let sandbox = Sandbox::admitted("check_task_and_entry_warnings")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file("src/main.knv", SECOND_TRAIT_PATH)
        .with_file(
            "tasks/show.knv",
            "(deftrait prints (rust \"std::fmt::Display\") i64)\n\n(deftask show () (println 1))\n",
        );
    let check = sandbox.compiler(&["check"]);
    let stderr = check.assert_exit_code(0).stderr();
    assert!(!stderr.starts_with('\n'), "{stderr}");
    assert_snapshot!(stderr);
}

#[test]
fn deftask_in_an_entry_module_is_an_error_beside_a_tasks_directory() {
    let check = Sandbox::with_tasks("deftask_in_main_beside_tasks")
        .with_file(
            "src/main.knv",
            "(deftask hidden () (println \"h\"))\n\n(defn main () (println \"m\"))\n",
        )
        .compiler(&["check"]);
    assert!(
        check
            .assert_exit_code(1)
            .stderr()
            .starts_with("error[L0359]: `deftask` defines a task only in a file under `tasks/`")
    );
}
