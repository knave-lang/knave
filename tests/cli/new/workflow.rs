use std::path::Path;

use super::VERSION_SLOT;
use crate::support::created_project_files::{SETUP_KNAVE_ACTION, WORKFLOW_FILE};
use crate::support::sandbox::Sandbox;

const SETUP_KNAVE_SCRIPT_NAME: &str = "read-version.sh";
const SETUP_KNAVE_SCRIPT_RUN: &str = "bash \"$GITHUB_ACTION_PATH/read-version.sh\"";
const SETUP_KNAVE_INSTALL: &str = "cargo install knave --version \"$KNAVE_VERSION\" --locked";
const SETUP_KNAVE_CACHE_KEY: &str =
    "key: knave-${{ env.KNAVE_VERSION }}-${{ runner.os }}-${{ runner.arch }}";
const MISSING_VERSION_ERROR: &str =
    "::error file=project.knv::project.knv records no :knave \"x.y.z\" on one line\n";

#[test]
fn new_writes_a_setup_knave_action_that_runs_its_script_and_installs_knave() {
    let sandbox = Sandbox::admitted("new_setup_knave_steps");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let action = sandbox.contents(&format!("demo-app/{SETUP_KNAVE_ACTION}"));
    for step in [
        SETUP_KNAVE_SCRIPT_RUN,
        SETUP_KNAVE_INSTALL,
        SETUP_KNAVE_CACHE_KEY,
    ] {
        assert!(action.contains(step), "{action}");
    }
    let action_folder = Path::new(SETUP_KNAVE_ACTION)
        .parent()
        .expect("the action lies in a folder");
    let script = sandbox
        .directory
        .join("demo-app")
        .join(action_folder)
        .join(SETUP_KNAVE_SCRIPT_NAME);
    assert!(script.exists(), "{}", script.display());
}

#[test]
fn new_writes_a_workflow_that_holds_no_version() {
    let sandbox = Sandbox::admitted("new_workflow_version");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let workflow = sandbox.contents(&format!("demo-app/{WORKFLOW_FILE}"));
    assert!(!workflow.contains(env!("CARGO_PKG_VERSION")));
    assert!(!workflow.contains(VERSION_SLOT));
}

#[test]
fn new_writes_a_workflow_that_says_knave_upgrade_rewrites_it() {
    let sandbox = Sandbox::admitted("new_workflow_owned");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let workflow = sandbox.contents(&format!("demo-app/{WORKFLOW_FILE}"));
    assert!(
        workflow.starts_with(
            "# `knave upgrade` rewrites this file. Put the project's own steps in another workflow.\n"
        ),
        "{workflow}"
    );
}

#[test]
fn new_writes_a_workflow_that_reads_the_version_from_the_project_file() {
    let sandbox = Sandbox::admitted("new_workflow_reads_version");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    assert_eq!(
        sandbox.run_version_step("demo-app"),
        (
            true,
            format!("KNAVE_VERSION={}\n", env!("CARGO_PKG_VERSION")),
            String::new()
        )
    );
}

#[test]
fn new_writes_a_workflow_that_builds_between_lint_and_test() {
    let sandbox = Sandbox::admitted("new_workflow_build_step");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let workflow = sandbox.contents(&format!("demo-app/{WORKFLOW_FILE}"));
    let commands: Vec<&str> = workflow
        .lines()
        .filter_map(|line| line.trim().strip_prefix("run: knave "))
        .collect();
    assert_eq!(commands, ["fmt --check", "lint", "build", "test"]);
}

#[test]
fn new_writes_a_workflow_that_fails_without_a_recorded_version() {
    let sandbox = Sandbox::admitted("new_workflow_without_version");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let sandbox = sandbox.with_file(
        "demo-app/project.knv",
        "; was :knave \"0.17.0\"\n(defproject demo-app)\n",
    );
    assert_eq!(
        sandbox.run_version_step("demo-app"),
        (false, String::new(), MISSING_VERSION_ERROR.to_string())
    );
}

#[test]
fn new_writes_a_workflow_that_fails_without_a_project_file() {
    let sandbox = Sandbox::admitted("new_workflow_without_project_file");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let sandbox = sandbox.without_file("demo-app/project.knv");
    assert_eq!(
        sandbox.run_version_step("demo-app"),
        (false, String::new(), MISSING_VERSION_ERROR.to_string())
    );
}

#[test]
fn new_writes_a_workflow_that_fails_on_a_version_two_spaces_from_its_key() {
    let sandbox = Sandbox::admitted("new_workflow_spaced_version");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let sandbox = sandbox.with_file(
        "demo-app/project.knv",
        "(defproject d :knave  \"0.20.2\")\n",
    );
    assert_eq!(
        sandbox.run_version_step("demo-app"),
        (false, String::new(), MISSING_VERSION_ERROR.to_string())
    );
}

#[test]
fn new_writes_a_workflow_that_skips_a_commented_version() {
    let sandbox = Sandbox::admitted("new_workflow_commented_version");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let sandbox = sandbox.with_file(
        "demo-app/project.knv",
        "(defproject demo-app\n  ; was :knave \"0.17.0\"\n  :knave \"0.19.0\")\n",
    );
    assert_eq!(
        sandbox.run_version_step("demo-app"),
        (true, "KNAVE_VERSION=0.19.0\n".to_string(), String::new())
    );
}

#[test]
fn new_writes_a_workflow_that_skips_a_comment_after_the_version() {
    let sandbox = Sandbox::admitted("new_workflow_trailing_comment");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let sandbox = sandbox.with_file(
        "demo-app/project.knv",
        "(defproject demo-app :knave \"0.19.0\") ; was :knave \"0.18.0\"\n",
    );
    assert_eq!(
        sandbox.run_version_step("demo-app"),
        (true, "KNAVE_VERSION=0.19.0\n".to_string(), String::new())
    );
}

#[test]
fn new_writes_a_workflow_that_skips_a_version_in_a_trailing_comment() {
    let sandbox = Sandbox::admitted("new_workflow_version_in_trailing_comment");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let sandbox = sandbox.with_file(
        "demo-app/project.knv",
        "(defproject demo-app) ; add :knave \"0.18.0\" later\n",
    );
    assert_eq!(
        sandbox.run_version_step("demo-app"),
        (false, String::new(), MISSING_VERSION_ERROR.to_string())
    );
}

#[test]
fn new_writes_a_workflow_that_reads_past_a_semicolon_in_a_string() {
    let sandbox = Sandbox::admitted("new_workflow_semicolon_in_string");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let sandbox = sandbox.with_file(
        "demo-app/project.knv",
        "(defproject demo-app :description \"a;b\" :knave \"0.19.0\")\n",
    );
    assert_eq!(
        sandbox.run_version_step("demo-app"),
        (true, "KNAVE_VERSION=0.19.0\n".to_string(), String::new())
    );
}

#[test]
fn new_writes_a_workflow_that_reads_past_an_escaped_quote_in_a_string() {
    let sandbox = Sandbox::admitted("new_workflow_escaped_quote_in_string");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let sandbox = sandbox.with_file(
        "demo-app/project.knv",
        "(defproject demo-app :description \"a\\\";b\" :knave \"0.19.0\") ; was :knave \"0.18.0\"\n",
    );
    assert_eq!(
        sandbox.run_version_step("demo-app"),
        (true, "KNAVE_VERSION=0.19.0\n".to_string(), String::new())
    );
}

#[test]
fn new_writes_a_workflow_that_reads_past_a_semicolon_in_a_string_across_lines() {
    let sandbox = Sandbox::admitted("new_workflow_semicolon_in_string_across_lines");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let sandbox = sandbox.with_file(
        "demo-app/project.knv",
        "(defproject d :description \"a\n b ; c\" :knave \"0.19.0\")\n",
    );
    assert_eq!(
        sandbox.run_version_step("demo-app"),
        (true, "KNAVE_VERSION=0.19.0\n".to_string(), String::new())
    );
}

#[test]
fn new_writes_a_workflow_that_fails_on_two_recorded_versions() {
    let sandbox = Sandbox::admitted("new_workflow_two_versions");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let sandbox = sandbox.with_file(
        "demo-app/project.knv",
        "(defproject demo-app\n  :knave \"0.18.0\"\n  :knave \"0.19.0\")\n",
    );
    assert_eq!(
        sandbox.run_version_step("demo-app"),
        (
            false,
            String::new(),
            "::error file=project.knv::project.knv records more than one :knave version\n"
                .to_string()
        )
    );
}

#[test]
fn new_writes_a_workflow_that_fails_on_two_versions_in_one_line() {
    let sandbox = Sandbox::admitted("new_workflow_two_versions_in_one_line");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let sandbox = sandbox.with_file(
        "demo-app/project.knv",
        "(defproject demo-app :knave \"0.18.0\" :knave \"0.19.0\")\n",
    );
    assert_eq!(
        sandbox.run_version_step("demo-app"),
        (
            false,
            String::new(),
            "::error file=project.knv::project.knv records more than one :knave version\n"
                .to_string()
        )
    );
}
