use knave::language::Language;

use super::{FORMATTED, UNFORMATTED};
use crate::support::expected_diagnostics::COMPILER_TOO_OLD_ERROR;
use crate::support::sandbox::Sandbox;
use crate::support::versions::{FILLED_VERSION, NEWER_VERSION};

#[test]
fn fmt_of_standard_input_refuses_under_an_older_compiler() {
    let sandbox = Sandbox::with_recorded_version("fmt_standard_input_older", NEWER_VERSION)
        .with_file(
            "demo-app/project.knv",
            &format!("(defproject demo-app :knave \"{NEWER_VERSION}\" :newkey \"x\")\n"),
        );
    let formatted = sandbox.compiler_reading_in("demo-app", UNFORMATTED, &["fmt", "-"]);
    let stderr = formatted.assert_exit_code(1).stderr();
    assert_eq!(
        stderr.matches(COMPILER_TOO_OLD_ERROR).count(),
        1,
        "{stderr}"
    );
    assert!(!stderr.contains("cannot load the project"), "{stderr}");
    assert_eq!(formatted.stdout(), "");
}

#[test]
fn fmt_refuses_an_older_compiler_before_it_writes_another_project() {
    let unformatted_project = format!(
        "(defproject first :description \"{}\")\n",
        "a description long enough that fmt lays out one key per line"
    );
    let sandbox = Sandbox::admitted("fmt_older_second_project")
        .with_file("first/project.knv", &unformatted_project)
        .with_file(
            "second/project.knv",
            &format!("(defproject second :knave \"{NEWER_VERSION}\")\n"),
        );
    let stderr = sandbox
        .compiler(&["fmt", "first", "second"])
        .assert_exit_code(1)
        .stderr();
    assert_eq!(
        stderr.matches(COMPILER_TOO_OLD_ERROR).count(),
        1,
        "{stderr}"
    );
    assert_eq!(sandbox.contents("first/project.knv"), unformatted_project);
}

#[test]
fn fmt_under_a_newer_compiler_shows_the_project_file_from_the_root() {
    let sandbox = Sandbox::with_recorded_version("fmt_newer_compiler_path", FILLED_VERSION);
    let stderr = sandbox
        .compiler_in("demo-app", &["fmt"])
        .assert_exit_code(0)
        .stderr();
    assert!(stderr.contains("--> project.knv:"), "{stderr}");
}

#[test]
fn a_compiler_older_than_a_nested_library_leaves_fmt_of_the_app_silent() {
    let sandbox = Sandbox::admitted("version_older_nested_library")
        .with_file(
            &format!("app/{}", Language::project_file_name()),
            "(defproject app (libraries (lib1 :path \"libs/lib1\")))\n",
        )
        .with_file(
            "app/src/main.knv",
            "(defn main ()\n  (println \"hello\"))\n",
        )
        .with_file(
            &format!("app/libs/lib1/{}", Language::project_file_name()),
            &format!("(defproject lib1 :knave \"{NEWER_VERSION}\")\n"),
        )
        .with_file(
            "app/libs/lib1/src/lib.knv",
            "(export help)\n\n(defn help () 1)\n",
        );
    for command in [&["fmt"][..], &["fmt", "--check"], &["check"]] {
        let stderr = sandbox
            .compiler_in("app", command)
            .assert_exit_code(0)
            .stderr();
        assert_eq!(
            stderr,
            "",
            "`knave {}` printed:\n{stderr}",
            command.join(" ")
        );
    }
    let stderr = sandbox
        .compiler_in("app/libs/lib1", &["fmt"])
        .assert_exit_code(1)
        .stderr();
    assert_eq!(
        stderr.matches(COMPILER_TOO_OLD_ERROR).count(),
        1,
        "{stderr}"
    );
}

#[test]
fn fmt_of_standard_input_under_an_older_compiler_fails_once() {
    let sandbox = Sandbox::with_recorded_version("version_older_fmt_input", NEWER_VERSION);
    let formatted = sandbox.compiler_reading_in(
        "demo-app",
        UNFORMATTED,
        &["fmt", "--stdin-path", "src/main.knv", "-"],
    );
    let stderr = formatted.assert_exit_code(1).stderr();
    assert_eq!(stderr.matches("[L073").count(), 1, "{stderr}");
    assert!(stderr.contains(COMPILER_TOO_OLD_ERROR), "{stderr}");
    assert_eq!(formatted.stdout(), "");
}

#[test]
fn fmt_under_a_newer_recorded_knave_lays_out_the_project() {
    let sandbox = Sandbox::with_recorded_version("version_newer_fmt", FILLED_VERSION)
        .with_file("demo-app/src/twice.knv", UNFORMATTED);
    sandbox
        .compiler_in("demo-app", &["fmt"])
        .assert_exit_code(0);
    assert_eq!(sandbox.contents("demo-app/src/twice.knv"), FORMATTED);
}
