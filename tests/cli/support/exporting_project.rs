use knave::language::Language;

use crate::support::sandbox::Sandbox;

const LINT_TASK: &str = "(deftask lint () (println \"no problems found\"))\n";

pub struct ExportingProject;

impl ExportingProject {
    pub fn of(test_name: &str, project: &str) -> Sandbox {
        Sandbox::admitted(test_name)
            .with_file(&Language::project_file_name(), project)
            .with_file("tasks/lint.knv", LINT_TASK)
    }
}
