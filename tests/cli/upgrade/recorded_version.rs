use std::fs;

use super::NOT_UTF8;
use crate::support::created_project_files::{
    EVERY_OWNED_FILE, GITATTRIBUTES_FILE, OUTDATED_LINE, WORKFLOW_FILE,
};
use crate::support::expected_diagnostics::COMPILER_TOO_OLD_ERROR;
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;
use crate::support::versions::{EARLIER_VERSION, FILLED_VERSION, NEWER_VERSION};

#[test]
fn upgrade_reads_every_knave_file_before_it_writes_one() {
    let sandbox = Sandbox::with_committed_project("upgrade_reads_before_writes").with_file(
        "demo-app/project.knv",
        &format!("(defproject demo-app :knave \"{EARLIER_VERSION}\")\n"),
    );
    let workflow = format!("demo-app/{WORKFLOW_FILE}");
    let changed = format!("{}{OUTDATED_LINE}", sandbox.contents(&workflow));
    let sandbox = sandbox.with_file(&workflow, &changed);
    fs::write(sandbox.directory.join(GITATTRIBUTES_FILE), NOT_UTF8)
        .expect("the sandbox accepts files");
    sandbox.git(
        "demo-app",
        &["commit", "--quiet", "--all", "--message", "Old"],
    );
    let before = sandbox.files_with_bytes("demo-app");
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    let stderr = upgrade.assert_exit_code(2).stderr();
    assert!(stderr.contains("`.gitattributes`"), "{stderr}");
    assert_eq!(sandbox.files_with_bytes("demo-app"), before);
}

#[test]
fn upgrade_takes_knave_files_with_crlf_endings_as_current() {
    let sandbox = Sandbox::with_committed_project("upgrade_crlf_files");
    let paths: Vec<String> = EVERY_OWNED_FILE
        .into_iter()
        .map(|path| format!("demo-app/{path}"))
        .collect();
    let sandbox = paths.iter().fold(sandbox, |sandbox, path| {
        let crlf = sandbox.contents(path).replace('\n', "\r\n");
        sandbox.with_file(path, &crlf)
    });
    sandbox.git(
        "demo-app",
        &["commit", "--quiet", "--all", "--message", "Crlf"],
    );
    let before = sandbox.files_with_bytes("demo-app");
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    let stderr = upgrade.assert_exit_code(0).stderr();
    assert!(
        stderr.starts_with("note: the project already uses Knave"),
        "{stderr}"
    );
    assert_eq!(sandbox.files_with_bytes("demo-app"), before);
}

#[test]
fn upgrade_of_a_current_project_changes_nothing() {
    let sandbox = Sandbox::with_committed_project("upgrade_current");
    let before = sandbox.files_with_contents("demo-app");
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    assert_snapshot!(Sandbox::without_version(
        &upgrade.assert_exit_code(0).stderr()
    ));
    assert_eq!(sandbox.files_with_contents("demo-app"), before);
}

#[test]
fn upgrade_outside_a_project_is_a_usage_error() {
    let sandbox = Sandbox::admitted("upgrade_outside_project");
    assert_snapshot!(sandbox.compiler(&["upgrade"]).assert_exit_code(2).stderr());
}

#[test]
fn upgrade_by_a_compiler_older_than_the_project_keeps_the_project_file() {
    let sandbox = Sandbox::with_recorded_version("upgrade_older_compiler", NEWER_VERSION);
    let before = sandbox.contents("demo-app/project.knv");
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    assert!(
        upgrade
            .assert_exit_code(1)
            .stderr()
            .contains(COMPILER_TOO_OLD_ERROR)
    );
    assert_eq!(sandbox.contents("demo-app/project.knv"), before);
}

#[test]
fn upgrade_of_an_earlier_version_records_it_without_the_warning() {
    let sandbox = Sandbox::with_recorded_version("upgrade_earlier_version", FILLED_VERSION);
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    assert_snapshot!(Sandbox::without_version(
        &upgrade.assert_exit_code(0).stderr()
    ));
    sandbox
        .compiler_in("demo-app", &["check"])
        .assert_silent_success();
}

#[test]
fn upgrade_keeps_a_comment_after_the_project_name_on_its_line() {
    let sandbox = Sandbox::admitted("upgrade_name_comment");
    sandbox.compiler(&["new", "demo"]).assert_silent_success();
    let sandbox = sandbox.committed("demo").with_file(
        "demo/project.knv",
        ";; my project\n(defproject demo ; the name\n  :version \"1.0.0\" ; ver\n  (dependencies (serde \"1.0\"))) ; trailing\n\n;; end\n",
    );
    sandbox
        .compiler_in("demo", &["upgrade"])
        .assert_exit_code(0);
    let project = sandbox.contents("demo/project.knv");
    assert!(
        project.contains("(defproject demo ; the name\n"),
        "{project}"
    );
}

#[test]
fn upgrade_reads_only_the_root_project_file() {
    let unreachable_libraries = [
        (
            "upgrade_uncached_git_library",
            "(libraries (gone :git \"https://example.invalid/x.git\" :rev \"0123456789abcdef0123456789abcdef01234567\"))",
        ),
        (
            "upgrade_missing_path_library",
            "(libraries (gone :path \"../gone\"))",
        ),
    ];
    for (test_name, libraries) in unreachable_libraries {
        let sandbox = Sandbox::with_outdated_project(test_name, &[]).with_file(
            "demo-app/project.knv",
            &format!("(defproject demo-app {libraries})\n"),
        );
        sandbox
            .compiler_in("demo-app", &["upgrade"])
            .assert_exit_code(0);
        let recorded = format!(":knave \"{}\"", env!("CARGO_PKG_VERSION"));
        let project = sandbox.contents("demo-app/project.knv");
        assert!(project.contains(&recorded), "{project}");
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
    }
}
