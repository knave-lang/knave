use std::fs;
use std::path::Path;

use knave::language::Language;

use crate::support::lending_libraries::{
    LENT_TASKS, LendingLibraries, OTHER_LENDER, OTHER_LENT_TASK,
};
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

#[test]
fn a_library_task_runs_with_its_arguments_and_no_library_lint() {
    let run = LendingLibraries::lint_only("library_task_run")
        .compiler_in("app", &["task", "check", "--path", "src"]);
    let run = run.assert_exit_code(0);
    assert_eq!(
        (run.stdout(), run.stderr()),
        ("checking src\n".to_string(), String::new())
    );
}

#[test]
fn a_library_task_runs_at_the_dependents_root() {
    let sandbox = LendingLibraries::lint_only("library_task_root");
    let root = fs::canonicalize(sandbox.directory.join("app")).expect("the app resolves");
    let run = sandbox.compiler_in("app", &["task", "where"]);
    assert_eq!(
        run.assert_exit_code(0).stdout(),
        format!("{}\n", root.display())
    );
}

#[test]
fn a_library_task_builds_beside_the_dependents_program() {
    let sandbox = LendingLibraries::lint_only("library_task_build");
    sandbox
        .compiler_in("app", &["task", "check"])
        .assert_exit_code(0);
    let binary = sandbox
        .directory
        .join("app/target/knave/app/library_tasks/lint/check/check");
    assert!(binary.is_file(), "no binary at {}", binary.display());
}

#[test]
fn a_library_task_copies_the_librarys_lock_and_never_writes_it_back() {
    let lock = "# a lock file\n";
    let sandbox =
        LendingLibraries::lint_only("library_task_lock").with_file("lint/Cargo.lock", lock);
    sandbox
        .compiler_in("app", &["task", "check"])
        .assert_exit_code(0);
    let copy = sandbox
        .directory
        .join("app/target/knave/app/library_tasks/lint/Cargo.lock");
    let read = |path: &Path| fs::read_to_string(path).expect("the lock file reads");
    assert_eq!(
        [
            read(&copy),
            read(&sandbox.directory.join("lint/Cargo.lock"))
        ],
        [lock, lock]
    );
}

#[test]
fn a_librarys_task_runs_beside_the_projects_own_tasks() {
    let run = LendingLibraries::lint_only("library_task_beside_own")
        .with_file(
            "app/tasks/own.knv",
            "(deftask deploy () (println \"deploying\"))\n",
        )
        .compiler_in("app", &["task", "check"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "checking .\n");
}

#[test]
fn a_task_of_a_librarys_library_does_not_reach_the_project() {
    let task = LendingLibraries::lint_only("library_task_nested")
        .with_file(
            "deep/project.knv",
            "(defproject deep (exported-tasks dig))\n",
        )
        .with_file(
            "deep/tasks/dig.knv",
            "(deftask dig () (println \"digging\"))\n",
        )
        .with_file(
            "lint/project.knv",
            "(defproject lint (libraries (deep :path \"../deep\")) (exported-tasks check where))\n",
        )
        .compiler_in("app", &["task", "dig"]);
    assert_snapshot!(task.assert_exit_code(2).stderr());
}

#[test]
fn the_listing_qualifies_a_name_the_projects_task_shadows() {
    let listing = LendingLibraries::lint_only("library_task_listing_shadowed")
        .with_file("hints/project.knv", "(defproject hints)\n")
        .with_file(
            "app/project.knv",
            "(defproject app (libraries (lint :path \"../lint\") (hints :path \"../hints\")))\n",
        )
        .with_file(
            "app/tasks/own.knv",
            "(deftask where () (println \"here\"))\n",
        )
        .compiler_in("app", &["task"]);
    assert_snapshot!(listing.assert_exit_code(0).stdout());
}

#[test]
fn a_qualified_task_runs_the_librarys_task() {
    let run = LendingLibraries::both("library_task_qualified")
        .compiler_in("app", &["task", "other/check"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "other check\n");
}

#[test]
fn the_projects_own_task_shadows_a_librarys() {
    let sandbox = LendingLibraries::lint_only("library_task_shadowed").with_file(
        "app/tasks/own.knv",
        "(deftask check () (println \"own check\"))\n",
    );
    let own = sandbox.compiler_in("app", &["task", "check"]);
    let lent = sandbox.compiler_in("app", &["task", "lint/check"]);
    assert_eq!(
        [
            own.assert_exit_code(0).stdout(),
            lent.assert_exit_code(0).stdout()
        ],
        ["own check\n", "checking .\n"]
    );
}

#[test]
fn library_task_names_that_resolve_to_nothing_are_usage_errors() {
    let sandbox = LendingLibraries::both("library_task_unresolved")
        .with_file("hints/project.knv", "(defproject hints)\n")
        .with_file("keymap/project.knv", "(defproject keymap)\n")
        .with_file(
            "app/tasks/tidy.knv",
            "(deftask tidy () (println \"tidy\"))\n",
        );
    let commit = sandbox.git_repository("keymap");
    let sandbox = sandbox.with_file(
        "app/project.knv",
        &format!(
            "(defproject app (libraries (lint :path \"../lint\") (other :path \"../other\") (hints :path \"../hints\") (keymap :git \"../keymap.git\" :rev \"{commit}\")))\n"
        ),
    );
    let errors: Vec<String> = [
        "check",
        "lnt/check",
        "hints/check",
        "keymap/bind",
        "lint/release",
        "release",
        "wher",
        "lint/",
        "/check",
        "lint/check/again",
    ]
    .iter()
    .map(|name| {
        sandbox
            .compiler_in("app", &["task", name])
            .assert_exit_code(2)
            .stderr()
    })
    .collect();
    assert_snapshot!(errors.join("---\n").replace(&commit, "<commit>"));
}

#[test]
fn a_task_named_after_a_library_without_exports_names_the_library_in_a_project_without_tasks() {
    let (sandbox, commit) =
        Sandbox::admitted("library_task_no_exports_no_tasks").with_git_library(None);
    let sandbox = sandbox.with_file("quiet/project.knv", "(defproject quiet)\n").with_file(
        &format!("git-app/{}", Language::project_file_name()),
        &format!(
            "(defproject app (libraries (keymap :git \"../keymap.git\" :rev \"{commit}\") (quiet :path \"../quiet\")))\n"
        ),
    );
    let errors: Vec<String> = ["keymap", "keymap/bind", "quiet", "quiet/check", "lint"]
        .iter()
        .map(|name| {
            sandbox
                .compiler_in("git-app", &["task", name])
                .assert_exit_code(2)
                .stderr()
        })
        .collect();
    assert_snapshot!(errors.join("---\n").replace(&commit, "<commit>"));
}

#[test]
fn three_libraries_exporting_one_name_are_each_named() {
    let task = LendingLibraries::both("library_task_three_way")
        .with_file("third/project.knv", OTHER_LENDER.replace("other", "third").as_str())
        .with_file("third/tasks/check.knv", OTHER_LENT_TASK)
        .with_file(
            "app/project.knv",
            "(defproject app (libraries (lint :path \"../lint\") (other :path \"../other\") (third :path \"../third\")))\n",
        )
        .compiler_in("app", &["task", "check"]);
    assert_snapshot!(task.assert_exit_code(2).stderr());
}

#[test]
fn a_missing_export_of_a_path_library_names_the_library() {
    let sandbox = LendingLibraries::lint_only("library_missing_export_path").with_file(
        "lint/project.knv",
        "(defproject lint (exported-tasks chek check))\n",
    );
    let task = sandbox.compiler_in("app", &["task", "lint/check"]);
    let stderr = task.assert_exit_code(1).stderr();
    assert_snapshot!(sandbox.masked(&stderr));
}

#[test]
fn a_missing_export_of_a_git_library_asks_for_another_commit() {
    let sandbox = Sandbox::admitted("library_missing_export_git")
        .with_file(
            "lint/project.knv",
            "(defproject lint (exported-tasks chek check))\n",
        )
        .with_file("lint/tasks/check.knv", LENT_TASKS);
    let commit = sandbox.git_repository("lint");
    let sandbox = sandbox.with_file(
        "app/project.knv",
        &format!("(defproject app (libraries (lint :git \"../lint.git\" :rev \"{commit}\")))\n"),
    );
    let task = sandbox.compiler_in("app", &["task", "lint/check"]);
    let stderr = task.assert_exit_code(1).stderr();
    assert_snapshot!(sandbox.masked(&stderr).replace(&commit, "<commit>"));
}

#[test]
fn a_linter_library_lints_a_dependent_that_has_no_tasks() {
    let sandbox = Sandbox::admitted("ledelint_like")
        .with_file(
            "linter/project.knv",
            "(defproject linter (exported-tasks linter))\n",
        )
        .with_file(
            "linter/tasks/linter.knv",
            "(deftask linter (:path string \".\")
  \"Counts the Knave files under a path.\"
  (println (str \"linted \" path)))
",
        )
        .with_file(
            "shop/project.knv",
            "(defproject shop (libraries (linter :path \"../linter\")))\n",
        )
        .with_file("shop/src/main.knv", "(defn main () (println \"shop\"))\n");
    let listing = sandbox.compiler_in("shop", &["task"]);
    let run = sandbox.compiler_in("shop/src", &["task", "linter", "--path", "src"]);
    assert_eq!(
        [
            listing.assert_exit_code(0).stdout(),
            run.assert_exit_code(0).stdout()
        ],
        [
            "linter\n  linter [--path .]  Counts the Knave files under a path.\n",
            "linted src\n"
        ]
    );
}
