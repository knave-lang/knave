use knave::language::Language;

use crate::support::expected_diagnostics::NEWER_COMPILER_WARNING;
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;
use crate::support::versions::{EARLIER_VERSION, FILLED_VERSION, NEWER_VERSION};

#[test]
fn a_compiler_older_than_the_project_fails_check() {
    let sandbox = Sandbox::with_recorded_version("version_older_compiler", NEWER_VERSION);
    let check = sandbox.compiler_in("demo-app", &["check"]);
    assert_snapshot!(Sandbox::without_version(
        &check.assert_exit_code(1).stderr()
    ));
}

#[test]
fn a_compiler_older_than_a_library_reports_the_library_problems_only() {
    let stderr = Sandbox::with_library_project(
        "version_older_library_unknown_key",
        &format!("(defproject lib1 :knave \"{NEWER_VERSION}\" :newkey \"x\")\n"),
    )
    .compiler_in("app", &["check"])
    .assert_exit_code(1)
    .stderr();
    assert!(stderr.contains("error[L0704]"), "{stderr}");
    assert!(!stderr.contains("L0736"), "{stderr}");
}

#[test]
fn a_compiler_older_than_a_library_checks_the_app_silently() {
    Sandbox::with_library_project(
        "version_older_library",
        &format!("(defproject lib1 :knave \"{NEWER_VERSION}\")\n"),
    )
    .compiler_in("app", &["check"])
    .assert_silent_success();
}

#[test]
fn a_compiler_newer_than_the_project_warns_when_a_library_fails_to_load() {
    let sandbox = Sandbox::admitted("version_newer_failing_library")
        .with_file(
            &format!("app/{}", Language::project_file_name()),
            &format!(
                "(defproject app :knave \"{EARLIER_VERSION}\" (libraries (lib1 :path \"../lib1\")))\n"
            ),
        )
        .with_file(
            "app/src/main.knv",
            "(defn main ()\n  (println \"hello\"))\n",
        )
        .with_file(
            &format!("lib1/{}", Language::project_file_name()),
            "(defproject lib1 :edition 1999)\n",
        )
        .with_file("lib1/src/lib.knv", "(export help)\n\n(defn help () 1)\n");
    let stderr = sandbox
        .compiler_in("app", &["check"])
        .assert_exit_code(1)
        .stderr();
    assert_eq!(
        stderr.matches(NEWER_COMPILER_WARNING).count(),
        1,
        "{stderr}"
    );
    assert!(stderr.contains("[L0717]"), "{stderr}");
}

#[test]
fn a_compiler_newer_than_the_project_warns_with_the_upgrade_help() {
    let sandbox = Sandbox::with_recorded_version("version_newer_help", FILLED_VERSION);
    let check = sandbox.compiler_in("demo-app", &["check"]);
    assert_snapshot!(Sandbox::without_version(
        &check.assert_exit_code(0).stderr()
    ));
}
