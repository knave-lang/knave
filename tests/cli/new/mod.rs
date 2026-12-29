mod git;
mod project_files;
mod usage;
mod workflow;

use crate::support::created_project_files::{
    INTEGRATION_TESTS_KEEPER, STARTER_TASK_FILE, STARTER_TEST_FILE,
};

const VERSION_SLOT: &str = "{knave-version}";
const EVERY_NEW_FILE: [&str; 13] = [
    ".agents/skills/writing-knave/SKILL.md",
    ".claude/skills/writing-knave/SKILL.md",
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
];
