use super::EVERY_NEW_FILE;
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

const FAILING_GIT: &str = "#!/bin/sh\nexit 1\n";

#[test]
fn new_runs_git_init() {
    let sandbox = Sandbox::admitted("new_git_init");
    sandbox
        .compiler_outside_git_in(".", &["new", "demo-app"])
        .assert_silent_success();
    assert!(sandbox.has_git_repository("demo-app"));
}

#[test]
fn new_inside_a_git_repository_runs_no_git_init() {
    let sandbox = Sandbox::admitted("new_inside_git");
    sandbox
        .compiler_outside_git_in(".", &["new", "outer"])
        .assert_silent_success();
    sandbox
        .compiler_outside_git_in("outer", &["new", "inner"])
        .assert_silent_success();
    assert!(!sandbox.has_git_repository("outer/inner"));
}

#[test]
fn new_without_git_writes_the_project_and_warns() {
    let sandbox = Sandbox::admitted("new_without_git").with_file("no-tools/.keep", "");
    let new = sandbox.compiler_with_path("no-tools", &["new", "demo-app"]);
    assert_snapshot!(new.assert_exit_code(0).stderr());
    assert_eq!(sandbox.project_files("demo-app"), EVERY_NEW_FILE);
}

#[test]
fn new_warns_when_git_init_fails() {
    let sandbox =
        Sandbox::admitted("new_git_init_fails").with_executable("failing-bin/git", FAILING_GIT);
    let new = sandbox.compiler_with_path("failing-bin", &["new", "demo-app"]);
    assert_snapshot!(new.assert_exit_code(0).stderr());
}

#[test]
fn new_warns_when_git_cannot_start() {
    let sandbox =
        Sandbox::admitted("new_git_cannot_start").with_file("locked-bin/git", FAILING_GIT);
    let new = sandbox.compiler_with_path("locked-bin", &["new", "demo-app"]);
    assert_snapshot!(new.assert_exit_code(0).stderr());
}
