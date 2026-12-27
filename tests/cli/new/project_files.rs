use super::{EVERY_NEW_FILE, VERSION_SLOT};
use crate::support::created_project_files::{
    AGENT_SKILL_PATHS, GITATTRIBUTES_FILE, INTEGRATION_TESTS_KEEPER, LINGUIST_LINE,
    READ_VERSION_SCRIPT, SETUP_KNAVE_ACTION, STARTER_TASK_FILE, STARTER_TEST_FILE, WORKFLOW_FILE,
};
use crate::support::sandbox::Sandbox;

const NEW_PROJECT_CHECKS: [&[&str]; 3] = [&["fmt", "--check"], &["lint"], &["test"]];
const SETUP_KNAVE_STEP: &str = "      - uses: ./.github/actions/setup-knave\n";
const STARTER_LIBRARY: &str =
    "(export shout)\n\n(use greeting greeting)\n\n(defn shout (name) (greeting name))\n";

#[test]
fn new_creates_a_project_that_runs() {
    let sandbox = Sandbox::admitted("new_project");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let run = sandbox.compiler_in("demo-app", &["run"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "hello, world\n");
}

#[test]
fn new_records_the_compiler_version_in_the_project_file() {
    let sandbox = Sandbox::admitted("new_project_version");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    assert_eq!(
        sandbox.contents("demo-app/project.knv"),
        format!(
            "(defproject demo-app :knave \"{}\")\n",
            env!("CARGO_PKG_VERSION")
        )
    );
}

#[test]
fn new_writes_a_gitignore_that_lists_the_build_and_doc_folders() {
    let sandbox = Sandbox::admitted("new_gitignore");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    assert_eq!(sandbox.contents("demo-app/.gitignore"), "/target/\n/doc/\n");
}

#[test]
fn new_writes_a_gitattributes_that_highlights_knave_as_clojure() {
    let sandbox = Sandbox::admitted("new_gitattributes");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    assert_eq!(sandbox.contents(GITATTRIBUTES_FILE), LINGUIST_LINE);
}

#[test]
fn new_writes_the_same_agent_skill_for_each_agent_tool() {
    let sandbox = Sandbox::admitted("new_agent_skill_folders");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let [shared, claude] = AGENT_SKILL_PATHS.map(|path| sandbox.contents(path));
    assert_eq!(shared, claude);
}

#[test]
fn new_writes_the_compiler_version_into_the_agent_skill() {
    let sandbox = Sandbox::admitted("new_agent_skill_version");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let skill = sandbox.contents(AGENT_SKILL_PATHS[0]);
    let version_line = format!("knave-version: \"{}\"\n", env!("CARGO_PKG_VERSION"));
    assert!(skill.contains(&version_line));
    assert!(!skill.contains(VERSION_SLOT));
}

#[test]
fn new_writes_every_component_by_default() {
    let sandbox = Sandbox::admitted("new_every_component");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    assert_eq!(sandbox.project_files("demo-app"), EVERY_NEW_FILE);
}

#[test]
fn new_skips_the_github_workflow() {
    let sandbox = Sandbox::admitted("new_skip_github");
    sandbox
        .compiler(&["new", "demo-app", "--skip-github"])
        .assert_silent_success();
    assert_eq!(
        sandbox.project_files("demo-app"),
        [
            ".agents/skills/writing-knave/SKILL.md",
            ".claude/skills/writing-knave/SKILL.md",
            ".gitignore",
            "project.knv",
            "src/greeting.knv",
            "src/main.knv",
            STARTER_TASK_FILE,
            INTEGRATION_TESTS_KEEPER,
            STARTER_TEST_FILE,
        ]
    );
    assert!(!sandbox.directory.join(GITATTRIBUTES_FILE).exists());
}

#[test]
fn new_skips_the_setup_knave_action_with_the_github_workflow() {
    let sandbox = Sandbox::admitted("new_skip_setup_knave");
    sandbox
        .compiler(&["new", "demo-app", "--skip-github"])
        .assert_silent_success();
    assert!(!sandbox.directory.join("demo-app/.github").exists());
}

#[test]
fn new_skips_the_agent_skill() {
    let sandbox = Sandbox::admitted("new_skip_agent_skill");
    sandbox
        .compiler(&["new", "demo-app", "--skip-agent-skill"])
        .assert_silent_success();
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
fn new_skips_git_and_keeps_the_github_workflow() {
    let sandbox = Sandbox::admitted("new_skip_git");
    sandbox
        .compiler(&["new", "demo-app", "--skip-git"])
        .assert_silent_success();
    assert_eq!(
        sandbox.project_files("demo-app"),
        [
            ".agents/skills/writing-knave/SKILL.md",
            ".claude/skills/writing-knave/SKILL.md",
            ".gitattributes",
            ".github/actions/setup-knave/action.yml",
            ".github/actions/setup-knave/read-version.sh",
            ".github/workflows/knave.yml",
            "project.knv",
            "src/greeting.knv",
            "src/main.knv",
            STARTER_TASK_FILE,
            INTEGRATION_TESTS_KEEPER,
            STARTER_TEST_FILE,
        ]
    );
    assert!(!sandbox.has_git_repository("demo-app"));
}

#[test]
fn new_writes_a_project_that_passes_its_own_checks() {
    let sandbox = Sandbox::admitted("new_project_checks");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    for check in NEW_PROJECT_CHECKS {
        sandbox.compiler_in("demo-app", check).assert_exit_code(0);
    }
}

#[test]
fn new_writes_a_test_of_the_programs_own_function() {
    let sandbox = Sandbox::admitted("new_starter_test");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let test = sandbox.compiler_in("demo-app", &["test"]);
    assert_eq!(
        test.assert_exit_code(0).stdout(),
        "running 1 test\ntest unit/greeting-tests/greeting-says-hello ... ok\n1 passed, 0 failed\n"
    );
}

#[test]
fn new_writes_a_task_that_greets_by_name() {
    let sandbox = Sandbox::admitted("new_starter_task");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let task = sandbox.compiler_in("demo-app", &["task", "greet", "--name", "Ana"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "hello, Ana\n");
}

#[test]
fn new_writes_a_workflow_that_runs_each_check() {
    let sandbox = Sandbox::admitted("new_workflow_checks");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let workflow = sandbox.contents("demo-app/.github/workflows/knave.yml");
    for check in NEW_PROJECT_CHECKS {
        let step = format!("run: knave {}\n", check.join(" "));
        assert!(workflow.contains(&step), "the workflow has no `{step}`");
    }
}

#[test]
fn new_writes_a_setup_knave_action_that_the_workflow_uses() {
    let sandbox = Sandbox::admitted("new_setup_knave_action");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let workflow = sandbox.contents(&format!("demo-app/{WORKFLOW_FILE}"));
    assert!(workflow.contains(SETUP_KNAVE_STEP), "{workflow}");
    for path in [SETUP_KNAVE_ACTION, READ_VERSION_SCRIPT] {
        assert!(
            sandbox.directory.join("demo-app").join(path).exists(),
            "{path}"
        );
    }
}

#[test]
fn a_new_project_made_a_library_passes_each_step_of_its_workflow() {
    let sandbox = Sandbox::admitted("library_project_workflow");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let sandbox = sandbox
        .without_file("demo-app/src/main.knv")
        .with_file("demo-app/src/lib.knv", STARTER_LIBRARY);
    for step in [&["fmt", "--check"][..], &["lint"], &["build"], &["test"]] {
        sandbox.compiler_in("demo-app", step).assert_exit_code(0);
    }
}
