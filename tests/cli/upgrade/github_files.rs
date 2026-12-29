use std::fs;
use std::os::unix::fs::PermissionsExt;

use super::NOT_UTF8;
use crate::support::created_project_files::{
    EVERY_OWNED_FILE, GITATTRIBUTES_FILE, LINGUIST_LINE, OUTDATED_LINE, READ_VERSION_SCRIPT,
    SETUP_KNAVE_ACTION, WORKFLOW_FILE,
};
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;
use crate::support::versions::EARLIER_VERSION;

const SETUP_KNAVE_FOLDER: &str = "demo-app/.github/actions/setup-knave";
const ACTIONS_FOLDER: &str = "demo-app/.github/actions";

#[test]
fn upgrade_rewrites_each_outdated_file_and_records_the_version() {
    let sandbox = Sandbox::with_outdated_project("upgrade_outdated_files", &[]);
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    assert_snapshot!(Sandbox::without_version(
        &upgrade.assert_exit_code(0).stderr()
    ));
    sandbox
        .compiler(&["new", "fresh-app"])
        .assert_silent_success();
    for path in EVERY_OWNED_FILE {
        assert_eq!(
            sandbox.contents(&format!("demo-app/{path}")),
            sandbox.contents(&format!("fresh-app/{path}")),
            "`{path}` holds an outdated text"
        );
    }
    assert_eq!(
        sandbox.contents("demo-app/project.knv"),
        format!(
            "(defproject demo-app :knave \"{}\")\n",
            env!("CARGO_PKG_VERSION")
        )
    );
}

#[test]
fn upgrade_rewrites_a_committed_workflow_with_an_added_step() {
    let sandbox = Sandbox::with_committed_project("upgrade_changed_workflow");
    let workflow = format!("demo-app/{WORKFLOW_FILE}");
    let current = sandbox.contents(&workflow);
    let changed = format!("{current}      - name: Build\n        run: knave task build\n");
    let sandbox = sandbox.with_file(&workflow, &changed);
    sandbox.git(
        "demo-app",
        &["commit", "--quiet", "--all", "--message", "Build"],
    );
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    assert_eq!(
        upgrade.assert_exit_code(0).stderr(),
        format!("rewrote `{WORKFLOW_FILE}`\n")
    );
    assert_eq!(sandbox.contents(&workflow), current);
}

#[test]
fn upgrade_rewrites_a_workflow_edited_since_the_last_commit() {
    let sandbox = Sandbox::with_committed_project("upgrade_edited_workflow");
    let workflow = format!("demo-app/{WORKFLOW_FILE}");
    let current = sandbox.contents(&workflow);
    let sandbox = sandbox.with_file(&workflow, &format!("{current}{OUTDATED_LINE}"));
    sandbox
        .compiler_in("demo-app", &["upgrade"])
        .assert_exit_code(0);
    assert_eq!(sandbox.contents(&workflow), current);
}

#[test]
fn upgrade_rewrites_an_edited_setup_knave_action() {
    let sandbox = Sandbox::with_committed_project("upgrade_edited_setup_knave");
    let action = format!("demo-app/{SETUP_KNAVE_ACTION}");
    let current = sandbox.contents(&action);
    let sandbox = sandbox.with_file(&action, &format!("{current}{OUTDATED_LINE}"));
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    assert_eq!(
        upgrade.assert_exit_code(0).stderr(),
        format!("rewrote `{SETUP_KNAVE_ACTION}`\n")
    );
    assert_eq!(sandbox.contents(&action), current);
}

#[test]
fn upgrade_keeps_the_workflow_when_the_setup_knave_action_cannot_be_written() {
    let sandbox = Sandbox::with_committed_project("upgrade_setup_knave_unwritable");
    let workflow = format!("demo-app/{WORKFLOW_FILE}");
    let outdated = format!("{}{OUTDATED_LINE}", sandbox.contents(&workflow));
    let sandbox = sandbox
        .with_file(&workflow, &outdated)
        .without_directory(ACTIONS_FOLDER)
        .with_file(ACTIONS_FOLDER, "");
    sandbox
        .compiler_in("demo-app", &["upgrade"])
        .assert_exit_code(2);
    assert_eq!(sandbox.contents(&workflow), outdated);
}

#[test]
fn upgrade_without_git_rewrites_the_workflow_with_no_warning() {
    let sandbox = Sandbox::with_committed_project("upgrade_without_git");
    let workflow = format!("demo-app/{WORKFLOW_FILE}");
    let current = sandbox.contents(&workflow);
    let sandbox = sandbox.with_file(&workflow, &format!("{current}{OUTDATED_LINE}"));
    let upgrade = sandbox.compiler_without_programs("demo-app", &["upgrade"]);
    let stderr = upgrade.assert_exit_code(0).stderr();
    assert!(!stderr.contains("warning"), "{stderr}");
    assert_eq!(sandbox.contents(&workflow), current);
}

#[test]
fn upgrade_keeps_the_recorded_version_when_a_write_fails() {
    let sandbox = Sandbox::with_recorded_version("upgrade_failed_write", EARLIER_VERSION);
    let workflow = format!("demo-app/{WORKFLOW_FILE}");
    let outdated = format!("{}{OUTDATED_LINE}", sandbox.contents(&workflow));
    let sandbox = sandbox.with_file(&workflow, &outdated);
    sandbox.git(
        "demo-app",
        &["commit", "--quiet", "--all", "--message", "Old"],
    );
    fs::set_permissions(
        sandbox.directory.join(&workflow),
        fs::Permissions::from_mode(Sandbox::READ_ONLY),
    )
    .expect("the sandbox sets permissions");
    let project = sandbox.contents("demo-app/project.knv");
    sandbox
        .compiler_in("demo-app", &["upgrade"])
        .assert_exit_code(2);
    assert_eq!(sandbox.contents("demo-app/project.knv"), project);
    assert!(project.contains(EARLIER_VERSION), "{project}");
}

#[test]
fn upgrade_appends_the_linguist_line_on_a_line_of_its_own() {
    let sandbox = Sandbox::with_committed_project("upgrade_linguist_appended")
        .with_file(GITATTRIBUTES_FILE, "*.png binary");
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    assert_eq!(
        upgrade.assert_exit_code(0).stderr(),
        "added the `*.knv` line to `.gitattributes`\n"
    );
    assert_eq!(
        sandbox.contents(GITATTRIBUTES_FILE),
        format!("*.png binary\n{LINGUIST_LINE}")
    );
}

#[test]
fn upgrade_replaces_an_outdated_linguist_line_in_place() {
    let sandbox = Sandbox::with_committed_project("upgrade_linguist_replaced").with_file(
        GITATTRIBUTES_FILE,
        "*.png binary\n*.knv linguist-language=Lisp\n*.txt text\n",
    );
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    assert_eq!(
        upgrade.assert_exit_code(0).stderr(),
        "rewrote the `*.knv` line of `.gitattributes`\n"
    );
    assert_eq!(
        sandbox.contents(GITATTRIBUTES_FILE),
        format!("*.png binary\n{LINGUIST_LINE}*.txt text\n")
    );
}

#[test]
fn upgrade_leaves_a_current_linguist_line_alone() {
    let written = format!("*.png binary\r\n{LINGUIST_LINE}*.txt text");
    let sandbox = Sandbox::with_committed_project("upgrade_linguist_current")
        .with_file(GITATTRIBUTES_FILE, &written);
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    let stderr = upgrade.assert_exit_code(0).stderr();
    assert!(!stderr.contains(".gitattributes"), "{stderr}");
    assert_eq!(sandbox.contents(GITATTRIBUTES_FILE), written);
}

#[test]
fn upgrade_writes_a_missing_gitattributes_beside_the_workflow() {
    let sandbox = Sandbox::with_committed_project("upgrade_missing_gitattributes")
        .without_file(GITATTRIBUTES_FILE);
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    assert_eq!(
        upgrade.assert_exit_code(0).stderr(),
        "wrote `.gitattributes`\n"
    );
    assert_eq!(sandbox.contents(GITATTRIBUTES_FILE), LINGUIST_LINE);
}

#[test]
fn upgrade_writes_a_missing_setup_knave_action_beside_the_workflow() {
    let sandbox = Sandbox::with_committed_project("upgrade_missing_setup_knave")
        .without_directory(SETUP_KNAVE_FOLDER);
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    assert_eq!(
        upgrade.assert_exit_code(0).stderr(),
        format!("wrote `{SETUP_KNAVE_ACTION}`\nwrote `{READ_VERSION_SCRIPT}`\n")
    );
    sandbox
        .compiler(&["new", "fresh-app"])
        .assert_silent_success();
    for path in [SETUP_KNAVE_ACTION, READ_VERSION_SCRIPT] {
        assert_eq!(
            sandbox.contents(&format!("demo-app/{path}")),
            sandbox.contents(&format!("fresh-app/{path}"))
        );
    }
}

#[test]
fn upgrade_without_the_workflow_writes_no_github_file() {
    let sandbox = Sandbox::with_committed_project("upgrade_missing_github")
        .without_file(GITATTRIBUTES_FILE)
        .without_file(&format!("demo-app/{WORKFLOW_FILE}"));
    sandbox
        .compiler_in("demo-app", &["upgrade"])
        .assert_exit_code(0);
    assert!(!sandbox.directory.join(GITATTRIBUTES_FILE).exists());
    assert!(
        !sandbox
            .directory
            .join("demo-app")
            .join(WORKFLOW_FILE)
            .exists()
    );
}

#[test]
fn upgrade_without_the_workflow_writes_no_setup_knave_file() {
    let sandbox = Sandbox::with_committed_project("upgrade_setup_knave_without_workflow")
        .without_file(&format!("demo-app/{READ_VERSION_SCRIPT}"))
        .without_file(&format!("demo-app/{WORKFLOW_FILE}"));
    sandbox
        .compiler_in("demo-app", &["upgrade"])
        .assert_exit_code(0);
    for path in [READ_VERSION_SCRIPT, WORKFLOW_FILE] {
        assert!(
            !sandbox.directory.join("demo-app").join(path).exists(),
            "{path}"
        );
    }
}

#[test]
fn upgrade_without_the_workflow_leaves_gitattributes_alone() {
    let sandbox = Sandbox::with_committed_project("upgrade_gitattributes_without_workflow")
        .without_file(&format!("demo-app/{WORKFLOW_FILE}"))
        .with_file(GITATTRIBUTES_FILE, "*.png binary");
    sandbox
        .compiler_in("demo-app", &["upgrade"])
        .assert_exit_code(0);
    assert_eq!(sandbox.contents(GITATTRIBUTES_FILE), "*.png binary");
}

#[test]
fn upgrade_rewrites_a_workflow_that_is_not_utf8() {
    let sandbox = Sandbox::with_committed_project("upgrade_workflow_not_utf8");
    let workflow = format!("demo-app/{WORKFLOW_FILE}");
    let current = sandbox.contents(&workflow);
    fs::write(sandbox.directory.join(&workflow), NOT_UTF8).expect("the sandbox accepts files");
    sandbox.git(
        "demo-app",
        &["commit", "--quiet", "--all", "--message", "Bytes"],
    );
    sandbox
        .compiler_in("demo-app", &["upgrade"])
        .assert_exit_code(0);
    assert_eq!(sandbox.contents(&workflow), current);
}

#[test]
fn upgrade_reports_a_gitattributes_that_is_not_utf8() {
    let sandbox = Sandbox::with_committed_project("upgrade_gitattributes_not_utf8");
    let gitattributes = sandbox.directory.join(GITATTRIBUTES_FILE);
    fs::write(&gitattributes, NOT_UTF8).expect("the sandbox accepts files");
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    let stderr = upgrade.assert_exit_code(2).stderr();
    assert!(
        stderr.contains("error: cannot read `.gitattributes`"),
        "{stderr}"
    );
    assert_eq!(fs::read(&gitattributes).expect("the file stays"), NOT_UTF8);
}
