use std::fs;

use knave::language::Language;

use crate::support::projects::{TASK_MODULE, TASK_PROJECT};
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

#[test]
fn task_cannot_reach_tests_through_a_dotted_entry_a_parent_path_or_a_link() {
    let support = "(export helper)\n\n(defn helper () (println \"from tests\"))\n";
    let dotted = Sandbox::admitted("task_tests_dotted")
        .with_file(
            &Language::project_file_name(),
            "(defproject dotted :entry \"./main.knv\")\n",
        )
        .with_file("main.knv", "(defn main () (println \"m\"))\n")
        .with_file("tests/support.knv", support)
        .with_file(
            "tasks/t.knv",
            "(use tests/support helper)\n\n(deftask t () (helper))\n",
        )
        .compiler(&["task", "t"]);
    let parent = Sandbox::admitted("task_tests_parent")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("tests/support.knv", support)
        .with_file(
            "tasks/t.knv",
            "(use ../tests/support helper)\n\n(deftask t () (helper))\n",
        )
        .compiler(&["task", "t"]);
    let linked_sandbox = Sandbox::admitted("task_tests_link")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("tests/support.knv", support)
        .with_file(
            "tasks/t.knv",
            "(use link/support helper)\n\n(deftask t () (helper))\n",
        );
    std::os::unix::fs::symlink("../tests", linked_sandbox.directory.join("src/link"))
        .expect("the sandbox accepts a symbolic link");
    let linked = linked_sandbox.compiler(&["task", "t"]);
    let reports = [dotted, parent, linked].map(|outcome| outcome.assert_exit_code(1).stderr());
    assert_snapshot!(reports.join("---\n"));
}

#[test]
fn task_module_hiding_a_source_module_names_the_tasks_directory() {
    let task = Sandbox::admitted("task_hides_source")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("src/util.knv", "(export x)\n\n(def x 1)\n")
        .with_file("tasks/util.knv", "(export x)\n\n(def x 2)\n")
        .with_file(
            "tasks/t.knv",
            "(use util x)\n\n(deftask t () (println x))\n",
        )
        .compiler(&["task", "t"]);
    assert_snapshot!(task.assert_exit_code(0).stderr());
}

#[test]
fn task_listing_warns_of_a_task_module_hiding_a_source_module() {
    let task = Sandbox::admitted("task_listing_hides_source")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("src/util.knv", "(export x)\n\n(def x 1)\n")
        .with_file("tasks/util.knv", "(export x)\n\n(def x 2)\n")
        .with_file(
            "tasks/t.knv",
            "(use util x)\n\n(deftask t () (println x))\n",
        )
        .compiler(&["task"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "t\n");
    assert_snapshot!(task.stderr());
}

#[test]
fn task_refuses_a_task_in_a_folder_that_the_task_tree_skips() {
    let task = Sandbox::admitted("task_in_hidden_folder")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file(
            "tasks/.hidden/more.knv",
            "(deftask hid () (println \"h\"))\n",
        )
        .with_file(
            "tasks/t.knv",
            "(use .hidden/more)\n\n(deftask t () (println \"t\"))\n",
        )
        .compiler(&["task"]);
    assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn task_refuses_a_task_in_a_library_that_lies_under_tasks() {
    let task = Sandbox::admitted("task_in_library_under_tasks")
        .with_file(
            &Language::project_file_name(),
            "(defproject chores (libraries (hints :path \"tasks/lib\")))\n",
        )
        .with_file("src/main.knv", TASK_MODULE)
        .with_file(
            "tasks/lib/project.knv",
            "(defproject hints :lib \"hints.knv\")\n",
        )
        .with_file(
            "tasks/lib/hints.knv",
            "(deftask lib-task () (println \"l\"))\n",
        )
        .with_file(
            "tasks/t.knv",
            "(use hints)\n\n(deftask t () (println \"t\"))\n",
        )
        .compiler(&["task"]);
    assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn task_tree_reads_a_folder_named_like_the_build_folder() {
    let task = Sandbox::admitted("task_in_target_folder")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file(
            "tasks/target/more.knv",
            "(deftask more () (println \"m\"))\n",
        )
        .compiler(&["task"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "more\n");
}

#[test]
fn task_refuses_a_task_in_a_project_file_under_tasks() {
    let task = Sandbox::admitted("task_in_project_file")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file(
            "tasks/sub/project.knv",
            "(deftask hid () (println \"h\"))\n",
        )
        .with_file(
            "tasks/t.knv",
            "(use sub/project)\n\n(deftask t () (println \"t\"))\n",
        )
        .compiler(&["task"]);
    assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn task_in_a_hidden_folder_of_a_library_under_tasks_names_the_hidden_folder() {
    let task = Sandbox::admitted("task_in_hidden_library_folder")
        .with_file(
            &Language::project_file_name(),
            "(defproject chores (libraries (hints :path \"tasks/lib\")))\n",
        )
        .with_file("src/main.knv", TASK_MODULE)
        .with_file(
            "tasks/lib/project.knv",
            "(defproject hints :lib \"hints.knv\")\n",
        )
        .with_file("tasks/lib/hints.knv", "(export x)\n\n(def x 1)\n")
        .with_file("tasks/lib/.priv/x.knv", "(deftask p () (println \"p\"))\n")
        .with_file(
            "tasks/t.knv",
            "(use hints/.priv/x)\n\n(deftask t () (println \"t\"))\n",
        )
        .compiler(&["task"]);
    assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn task_in_a_dotted_hidden_folder_names_the_hidden_folder() {
    let task = Sandbox::admitted("task_in_dotted_hidden_folder")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file(
            "tasks/.shared.d/more.knv",
            "(deftask more () (println \"m\"))\n",
        )
        .with_file(
            "tasks/t.knv",
            "(use .shared.d/more)\n\n(deftask t () (println \"t\"))\n",
        )
        .compiler(&["task"]);
    assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn task_tree_reads_its_target_folder_beside_a_project_file() {
    let task = Sandbox::admitted("task_target_beside_project_file")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("tasks/project.knv", "(defproject inner)\n")
        .with_file(
            "tasks/target/more.knv",
            "(deftask more () (println \"m\"))\n",
        )
        .with_file(
            "tasks/t.knv",
            "(use target/more)\n\n(deftask t () (println \"t\"))\n",
        )
        .compiler(&["task"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "more\nt\n");
}

#[test]
fn task_reached_through_a_hidden_link_beside_hidden_folders_runs() {
    let sandbox = Sandbox::admitted("task_other_path_beside_hidden")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("tasks/.a/keep.knv", "(def kept 1)\n")
        .with_file("tasks/.b/keep.knv", "(def kept 2)\n")
        .with_file("tasks/sub/more.knv", "(deftask more () (println \"m\"))\n")
        .with_file(
            "tasks/t.knv",
            "(use .alias/more)\n\n(deftask t () (println \"t\"))\n",
        );
    std::os::unix::fs::symlink("sub", sandbox.directory.join("tasks/.alias"))
        .expect("the sandbox can hold a symbolic link");
    let task = sandbox.compiler(&["task", "t"]);
    assert_eq!(
        task.assert_exit_code(0).stdout(),
        "t
"
    );
}

#[test]
fn task_dotted_use_through_a_link_names_the_file_it_reaches() {
    let sandbox = Sandbox::admitted("task_dotted_use_through_link")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file(
            "tests/support.knv",
            "(export helper)\n\n(defn helper () 1)\n",
        )
        .with_file("tests/x/keep.knv", "(def kept 1)\n")
        .with_file(
            "tasks/t.knv",
            "(use link/../support helper)\n\n(deftask t () (println (helper)))\n",
        );
    std::os::unix::fs::symlink("../tests/x", sandbox.directory.join("tasks/link"))
        .expect("the sandbox can hold a symbolic link");
    let support = fs::canonicalize(sandbox.directory.join("tests/support.knv"))
        .expect("the support file resolves");
    let task = sandbox.compiler(&["task", "t"]);
    let stderr = task.assert_exit_code(1).stderr();
    assert!(
        stderr.contains(&format!(
            "`{}` exists, under a directory a task cannot reach this way",
            support.display()
        )),
        "{stderr}"
    );
}

#[test]
fn task_library_under_tests_with_a_dotted_use_helps_with_its_path() {
    let sandbox = Sandbox::admitted("task_library_under_tests_dotted")
        .with_file(
            &Language::project_file_name(),
            "(defproject chores (libraries (fixtures :path \"tests/support-lib\")))\n",
        )
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("tests/support-lib/project.knv", "(defproject fixtures)\n")
        .with_file(
            "tests/support-lib/src/lib.knv",
            "(use ./pad)\n\n(export helper)\n\n(defn helper () 1)\n",
        )
        .with_file("tests/support-lib/src/pad.knv", "(def kept 1)\n")
        .with_file(
            "tasks/t.knv",
            "(use fixtures helper)\n\n(deftask t () (println (helper)))\n",
        );
    let task = sandbox.compiler(&["task", "t"]);
    assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn task_reaching_a_task_file_through_a_hidden_link_before_the_tree_is_told_its_tree_path() {
    let sandbox = Sandbox::admitted("task_link_before_tree")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("tasks/sub/more.knv", "(deftask more () (println \"m\"))\n")
        .with_file(
            "tasks/a.knv",
            "(use .alias/more)\n\n(deftask a () (println \"a\"))\n",
        );
    std::os::unix::fs::symlink("sub", sandbox.directory.join("tasks/.alias"))
        .expect("the sandbox can hold a symbolic link");
    let task = sandbox.compiler(&["task", "a"]);
    assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn task_with_a_linked_folder_inside_tasks_runs() {
    let sandbox = Sandbox::admitted("task_linked_folder_inside")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("tasks/sub/more.knv", "(deftask more () (println \"m\"))\n")
        .with_file("tasks/a.knv", "(deftask a () (println \"a\"))\n");
    std::os::unix::fs::symlink("sub", sandbox.directory.join("tasks/alias"))
        .expect("the sandbox can hold a symbolic link");
    let task = sandbox.compiler(&["task", "a"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "a\n");
}

#[test]
fn task_in_a_hidden_folder_reached_through_a_link_runs() {
    let sandbox = Sandbox::admitted("task_link_to_hidden_folder")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("tasks/a.knv", "(deftask a () (println \"a\"))\n")
        .with_file("tasks/.more/m.knv", "(deftask more () (println \"m\"))\n");
    std::os::unix::fs::symlink(".more", sandbox.directory.join("tasks/more"))
        .expect("the sandbox can hold a symbolic link");
    let task = sandbox.compiler(&["task", "more"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "m\n");
}

#[test]
fn task_reached_through_a_hidden_link_runs_with_the_tree_module() {
    let sandbox = Sandbox::admitted("task_through_hidden_link")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("tasks/sub/more.knv", "(deftask more () (println \"m\"))\n")
        .with_file(
            "tasks/t.knv",
            "(use .alias/more)\n\n(deftask t () (println \"t\"))\n",
        );
    std::os::unix::fs::symlink("sub", sandbox.directory.join("tasks/.alias"))
        .expect("the sandbox can hold a symbolic link");
    let task = sandbox.compiler(&["task", "t"]);
    assert_eq!(
        task.assert_exit_code(0).stdout(),
        "t
"
    );
}

#[test]
fn task_in_the_second_hidden_folder_names_the_hidden_folder() {
    let task = Sandbox::admitted("task_in_second_hidden_folder")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("tasks/.a/keep.knv", "(def kept 1)\n")
        .with_file("tasks/.b/more.knv", "(deftask more () (println \"m\"))\n")
        .with_file(
            "tasks/t.knv",
            "(use .b/more)\n\n(deftask t () (println \"t\"))\n",
        )
        .compiler(&["task"]);
    assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn task_file_whose_name_cannot_be_a_module_is_a_usage_error() {
    let task = Sandbox::with_tasks("task_unnamable_file")
        .with_file("tasks/Has Space.knv", "(deftask spaced () (println 1))\n")
        .compiler(&["task"]);
    assert_snapshot!(task.assert_exit_code(2).stderr());
}

#[test]
fn task_tree_keeps_its_subdirectories_and_skips_a_link_that_leaves_it() {
    let sandbox = Sandbox::with_tasks("task_tree_links")
        .with_file(
            "tests/support.knv",
            "(export helper)\n\n(defn helper () (println \"t\"))\n",
        )
        .with_file(
            "tasks/shared/text.knv",
            "(export word)\n\n(def word \"shared\")\n",
        )
        .with_file(
            "tasks/uses.knv",
            "(use shared/text word)\n\n(deftask shared () (println word))\n",
        );
    std::os::unix::fs::symlink("../tests", sandbox.directory.join("tasks/link"))
        .expect("the sandbox accepts a symbolic link");
    let shared = sandbox.compiler(&["task", "shared"]);
    let linked = sandbox
        .with_file(
            "tasks/linked.knv",
            "(use link/support helper)\n\n(deftask linked () (helper))\n",
        )
        .compiler(&["task", "linked"]);
    assert_eq!(shared.assert_exit_code(0).stdout(), "shared\n");
    let report = linked.assert_exit_code(1).stderr();
    assert!(!report.contains("<tasks>"));
    assert!(report.contains(" --> tasks/linked.knv:1:6"));
}
