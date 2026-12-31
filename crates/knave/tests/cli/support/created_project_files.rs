pub const STARTER_TEST_FILE: &str = "tests/unit/greeting-tests.knv";
pub const INTEGRATION_TESTS_KEEPER: &str = "tests/integration/.gitkeep";
pub const STARTER_TASK_FILE: &str = "tasks/greet.knv";
pub const WORKFLOW_FILE: &str = ".github/workflows/knave.yml";
pub const GITATTRIBUTES_FILE: &str = "demo-app/.gitattributes";
pub const LINGUIST_LINE: &str = "*.knv linguist-language=Clojure linguist-detectable=false\n";
pub const SETUP_KNAVE_ACTION: &str = ".github/actions/setup-knave/action.yml";
pub const READ_VERSION_SCRIPT: &str = ".github/actions/setup-knave/read-version.sh";
pub const EVERY_OWNED_FILE: [&str; 5] = [
    ".agents/skills/writing-knave/SKILL.md",
    ".claude/skills/writing-knave/SKILL.md",
    ".github/actions/setup-knave/action.yml",
    ".github/actions/setup-knave/read-version.sh",
    ".github/workflows/knave.yml",
];
pub const OUTDATED_LINE: &str = "# a line an earlier Knave wrote\n";
pub const AGENT_SKILL_PATHS: [&str; 2] = [
    "demo-app/.agents/skills/writing-knave/SKILL.md",
    "demo-app/.claude/skills/writing-knave/SKILL.md",
];
