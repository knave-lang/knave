use knave::language::Language;

use crate::support::expected_diagnostics::{COMPILER_TOO_OLD_ERROR, NEWER_COMPILER_WARNING};
use crate::support::sandbox::Sandbox;
use crate::support::versions::{FILLED_VERSION, NEWER_VERSION};

const HELLO_TASK: &str = "(deftask hello ()\n  (println \"hello\"))\n";
const VERSION_CHECKED_COMMANDS: [&[&str]; 4] =
    [&["fmt"], &["lint"], &["build"], &["task", "hello"]];

#[test]
fn a_compiler_older_than_a_project_with_an_unknown_key_reports_only_the_version() {
    let sandbox = Sandbox::with_recorded_version("version_older_unknown_key", NEWER_VERSION)
        .with_file(
            "demo-app/project.knv",
            &format!(
                "(defproject demo-app :knave \"{NEWER_VERSION}\" :newkey \"x\" :description \"{}\")\n",
                "a description long enough that fmt lays out one key per line"
            ),
        );
    let before = sandbox.files_with_contents("demo-app");
    for command in [
        &["check"][..],
        &["upgrade"],
        &["fmt"],
        &["fmt", "--check"],
        &["fmt", "project.knv"],
    ] {
        let stderr = sandbox
            .compiler_in("demo-app", command)
            .assert_exit_code(1)
            .stderr();
        assert_eq!(
            stderr.matches(COMPILER_TOO_OLD_ERROR).count(),
            1,
            "`knave {}` printed:\n{stderr}",
            command.join(" ")
        );
        assert!(!stderr.contains("L0704"), "{stderr}");
        assert!(!stderr.contains("cannot load the project"), "{stderr}");
        assert_eq!(sandbox.files_with_contents("demo-app"), before);
    }
}

#[test]
fn a_compiler_older_than_the_app_reports_only_the_version_before_its_libraries() {
    let sandbox = Sandbox::admitted("version_older_app_before_libraries")
        .with_file(
            &format!("app/{}", Language::project_file_name()),
            &format!(
                "(defproject app :knave \"{NEWER_VERSION}\" (libraries (lib1 :path \"../lib1\")))\n"
            ),
        )
        .with_file(
            "app/src/main.knv",
            "(defn main ()\n  (println \"hello\"))\n",
        )
        .with_file(
            &format!("lib1/{}", Language::project_file_name()),
            "(defproject lib1 :newkey \"x\")\n",
        )
        .with_file("lib1/src/lib.knv", "(export help)\n\n(defn help () 1)\n");
    for command in [&["check"][..], &["lint"], &["upgrade"], &["fmt"]] {
        let stderr = sandbox
            .compiler_in("app", command)
            .assert_exit_code(1)
            .stderr();
        assert_eq!(
            stderr.matches(COMPILER_TOO_OLD_ERROR).count(),
            1,
            "`knave {}` printed:\n{stderr}",
            command[0]
        );
        assert!(
            !stderr.contains("L0704"),
            "`knave {}` printed:\n{stderr}",
            command[0]
        );
    }
}

#[test]
fn a_compiler_newer_than_the_project_warns_once_per_command() {
    let sandbox = Sandbox::with_recorded_version("version_newer_compiler", FILLED_VERSION);
    for command in [
        &["check"][..],
        &["run"],
        &["test"],
        &["fmt", "project.knv"],
        &["fmt", "--check", "project.knv"],
        &["fmt", "src/main.knv", "project.knv"],
        &["eval", "src/main.knv", "(greeting \"Ana\")"],
    ] {
        let stderr = sandbox
            .compiler_in("demo-app", command)
            .assert_exit_code(0)
            .stderr();
        assert_eq!(
            stderr.matches(NEWER_COMPILER_WARNING).count(),
            1,
            "`knave {}` printed:\n{stderr}",
            command.join(" ")
        );
    }
    let repl = sandbox.compiler_reading_in(
        "demo-app",
        "(greeting \"Ana\")\n(greeting \"Ana\")\n",
        &["repl"],
    );
    let stderr = repl.assert_exit_code(0).stderr();
    assert_eq!(
        stderr.matches(NEWER_COMPILER_WARNING).count(),
        1,
        "`knave repl` printed:\n{stderr}"
    );
}

#[test]
fn a_compiler_older_than_the_project_fails_each_command_once() {
    let sandbox = Sandbox::with_recorded_version("version_older_commands", NEWER_VERSION)
        .with_file("demo-app/tasks/hello.knv", HELLO_TASK);
    for command in VERSION_CHECKED_COMMANDS {
        let stderr = sandbox
            .compiler_in("demo-app", command)
            .assert_exit_code(1)
            .stderr();
        assert_eq!(
            stderr.matches("[L073").count(),
            1,
            "`knave {}` printed:\n{stderr}",
            command.join(" ")
        );
        assert!(stderr.contains(COMPILER_TOO_OLD_ERROR), "{stderr}");
    }
}

#[test]
fn a_compiler_newer_than_the_project_warns_once_in_each_command() {
    let sandbox = Sandbox::with_recorded_version("version_newer_commands", FILLED_VERSION)
        .with_file("demo-app/tasks/hello.knv", HELLO_TASK);
    for command in VERSION_CHECKED_COMMANDS {
        let stderr = sandbox
            .compiler_in("demo-app", command)
            .assert_exit_code(0)
            .stderr();
        assert_eq!(
            stderr.matches("[L073").count(),
            1,
            "`knave {}` printed:\n{stderr}",
            command.join(" ")
        );
        assert!(stderr.contains(NEWER_COMPILER_WARNING), "{stderr}");
        assert!(!stderr.contains("cannot load the project"), "{stderr}");
    }
}

#[test]
fn a_project_without_a_recorded_version_reports_no_version() {
    let sandbox = Sandbox::admitted("version_unrecorded");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let sandbox = sandbox.with_file("demo-app/project.knv", "(defproject demo-app)\n");
    for command in [["check"], ["run"], ["test"]] {
        let stderr = sandbox
            .compiler_in("demo-app", &command)
            .assert_exit_code(0)
            .stderr();
        assert!(
            !stderr.contains("[L073"),
            "`knave {}` printed:\n{stderr}",
            command[0]
        );
    }
}
