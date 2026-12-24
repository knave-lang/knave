use knave::language::Language;

use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

#[test]
fn run_uses_a_path_library_and_the_library_it_lists() {
    let sandbox = Sandbox::admitted("library_run").with_fixture_tree("libraries");
    let run = sandbox.compiler_in("app", &["run"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "hi!k\n!\n");
}

#[test]
fn a_library_listed_twice_at_one_source_loads_once() {
    let sandbox = Sandbox::admitted("library_listed_twice").with_fixture_tree("libraries");
    let run = sandbox.compiler_in("listed-twice", &["run"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "hi!k\n");
}

#[test]
fn run_fetches_a_git_library_into_the_cache_by_commit() {
    let (sandbox, commit) = Sandbox::admitted("git_library_run").with_git_library(None);
    let run = sandbox.compiler_in("git-app/src", &["run"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "k\n");
    let checkout = sandbox
        .directory
        .join(Sandbox::CACHE_DIRECTORY)
        .join(Language::NAME)
        .join("git")
        .join(&commit);
    assert!(checkout.join("src/lib.knv").is_file());
}

#[test]
fn two_git_libraries_share_one_store() {
    let sandbox = Sandbox::admitted("git_library_two").with_fixture_tree("libraries");
    let keymap = sandbox.git_repository("keymap");
    let marks = sandbox.git_repository("marks");
    let project = format!(
        "(defproject app (libraries (keymap :git \"../keymap.git\" :rev \"{keymap}\") (marks :git \"../marks.git\" :rev \"{marks}\")))\n"
    );
    let sandbox = sandbox.with_file(
        &format!("two-git-app/{}", Language::project_file_name()),
        &project,
    );
    let run = sandbox.compiler_in("two-git-app", &["run"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "k?\n");
}

#[test]
fn a_git_library_may_list_another_git_library() {
    let sandbox = Sandbox::admitted("git_library_nested_git").with_fixture_tree("libraries");
    let inner = sandbox.git_repository("inner-git");
    let bundle = sandbox.directory.join("outer-git/inner.bundle");
    sandbox.git(
        "inner-git-source",
        &[
            "bundle",
            "create",
            "--quiet",
            &bundle.display().to_string(),
            "--all",
        ],
    );
    let outer_project = format!(
        "(defproject outer-git (libraries (inner-git :git \"inner.bundle\" :rev \"{inner}\")))\n"
    );
    let sandbox = sandbox.with_file(
        &format!("outer-git/{}", Language::project_file_name()),
        &outer_project,
    );
    let outer = sandbox.git_repository("outer-git");
    let project = format!(
        "(defproject app (libraries (outer-git :git \"../outer-git.git\" :rev \"{outer}\")))\n"
    );
    let sandbox = sandbox
        .with_file(
            &format!("git-app/{}", Language::project_file_name()),
            &project,
        )
        .with_file(
            "git-app/src/main.knv",
            "(use outer-git)\n\n(defn main ()\n  (println \"hi\"))\n",
        );
    let run = sandbox.compiler_in("git-app", &["run"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "hi\n");
}

#[test]
fn project_modules_keep_the_order_of_program_modules_around_a_library() {
    let sandbox = Sandbox::admitted("module_order").with_fixture_tree("libraries");
    let run = sandbox.compiler_in("module-order-app", &["run"]);
    assert_snapshot!(run.assert_exit_code(0).stdout());
}

#[test]
fn use_of_one_file_by_one_path_twice_loads_it_once() {
    let sandbox = Sandbox::admitted("use_one_path_twice")
        .with_file(
            "main.knv",
            "(use shapes/box count)\n(use shapes/box size)\n\n(defn main () (println (+ count (size))))\n",
        )
        .with_file(
            "shapes/box.knv",
            "(export count size)\n\n(def count 1)\n\n(defn size () 2)\n",
        );
    let run = sandbox.compiler(&["run", "main.knv"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "3\n");
}

#[test]
fn libraries_that_list_one_library_under_two_names_both_load_it() {
    let sandbox = Sandbox::admitted("two_names_for_one_library")
        .with_file(
            &Language::project_file_name(),
            "(defproject app\n  (libraries (a :path \"libs/a\") (b :path \"libs/b\")))\n",
        )
        .with_file(
            "src/main.knv",
            "(use a fa)\n(use b fb)\n\n(defn main () (println (+ (fa) (fb))))\n",
        )
        .with_file(
            "libs/a/project.knv",
            "(defproject a\n  (libraries (c :path \"../c\")))\n",
        )
        .with_file(
            "libs/a/src/lib.knv",
            "(use c one)\n\n(export fa)\n\n(defn fa () one)\n",
        )
        .with_file(
            "libs/b/project.knv",
            "(defproject b\n  (libraries (cc :path \"../c\")))\n",
        )
        .with_file(
            "libs/b/src/lib.knv",
            "(use cc one)\n\n(export fb)\n\n(defn fb () one)\n",
        )
        .with_file("libs/c/project.knv", "(defproject c)\n")
        .with_file("libs/c/src/lib.knv", "(export one)\n\n(def one 1)\n");
    let run = sandbox.compiler(&["run"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "2\n");
}
