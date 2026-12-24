use knave::language::Language;

use crate::support::lints_fixture::LintsFixture;
use crate::support::projects::TASK_WITH_A_PLACEHOLDER_LINK;
use crate::support::sandbox::Sandbox;

#[test]
fn check_exits_zero_on_a_lint_that_the_task_tree_prints() {
    let sandbox = Sandbox::admitted("check_task_lint")
        .with_file(&Language::project_file_name(), "(defproject chores)\n")
        .with_file("src/main.knv", "(defn main () (println 1))\n")
        .with_file("tasks/chores.knv", TASK_WITH_A_PLACEHOLDER_LINK);
    let check = sandbox.compiler(&["check"]);
    let stderr = check.assert_exit_code(0).stderr();
    assert!(stderr.contains("warning[L0802]"), "{stderr}");
}

#[test]
fn check_passes_on_a_lint_with_no_level() {
    let (code, stderr) = LintsFixture::check(None);
    assert_eq!(code, Some(0), "{stderr}");
    assert!(stderr.contains("warning[L0803]"), "{stderr}");
}

#[test]
fn check_passes_on_a_warned_lint_and_prints_it() {
    let (code, stderr) = LintsFixture::check(Some("warn"));
    assert_eq!(code, Some(0), "{stderr}");
    assert!(stderr.contains("warning[L0803]"), "{stderr}");
}

#[test]
fn check_passes_on_an_allowed_lint_and_prints_nothing() {
    let (code, stderr) = LintsFixture::check(Some("allow"));
    assert_eq!(code, Some(0), "{stderr}");
    assert!(!stderr.contains("L0803"), "{stderr}");
}

#[test]
fn check_fails_on_a_denied_lint_and_prints_it_as_an_error() {
    let (code, stderr) = LintsFixture::check(Some("deny"));
    assert_eq!(code, Some(1), "{stderr}");
    assert!(stderr.contains("error[L0803]"), "{stderr}");
}
