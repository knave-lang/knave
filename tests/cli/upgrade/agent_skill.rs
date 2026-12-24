use crate::support::created_project_files::{
    AGENT_SKILL_PATHS, INTEGRATION_TESTS_KEEPER, STARTER_TASK_FILE, STARTER_TEST_FILE,
};
use crate::support::sandbox::Sandbox;

#[test]
fn upgrade_writes_a_missing_copy_of_the_skill() {
    let [kept, missing] = AGENT_SKILL_PATHS;
    let sandbox =
        Sandbox::with_committed_project("upgrade_missing_skill_copy").without_file(missing);
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    assert_eq!(
        upgrade.assert_exit_code(0).stderr(),
        format!("wrote `{}`\n", missing.trim_start_matches("demo-app/"))
    );
    assert_eq!(sandbox.contents(missing), sandbox.contents(kept));
}

#[test]
fn upgrade_writes_no_skill_when_both_copies_are_missing() {
    let sandbox = AGENT_SKILL_PATHS.into_iter().fold(
        Sandbox::with_committed_project("upgrade_missing_skill"),
        |sandbox, path| sandbox.without_file(path),
    );
    sandbox
        .compiler_in("demo-app", &["upgrade"])
        .assert_exit_code(0);
    for path in AGENT_SKILL_PATHS {
        assert!(!sandbox.directory.join(path).exists(), "{path}");
    }
}

#[test]
fn upgrade_writes_no_skill_into_a_project_made_without_one() {
    let sandbox = Sandbox::with_outdated_project("upgrade_without_skill", &["--skip-agent-skill"]);
    sandbox
        .compiler_in("demo-app", &["upgrade"])
        .assert_exit_code(0);
    assert_eq!(
        sandbox.project_files("demo-app"),
        [
            ".gitattributes",
            ".github/actions/setup-knave/action.yml",
            ".github/actions/setup-knave/read-version.sh",
            ".github/workflows/knave.yml",
            ".gitignore",
            "project.knv",
            "src/greeting.knv",
            "src/main.knv",
            STARTER_TASK_FILE,
            INTEGRATION_TESTS_KEEPER,
            STARTER_TEST_FILE,
        ]
    );
}

#[test]
fn upgrade_of_a_current_project_without_a_skill_says_it_is_current() {
    let sandbox = Sandbox::admitted("upgrade_current_without_skill");
    sandbox
        .compiler(&["new", "demo-app", "--skip-agent-skill"])
        .assert_silent_success();
    let sandbox = sandbox.committed("demo-app");
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    assert!(
        upgrade
            .assert_exit_code(0)
            .stderr()
            .starts_with("note: the project already uses Knave")
    );
}
