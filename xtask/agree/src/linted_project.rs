use std::path::{Path, PathBuf};

use crate::subject_program::SubjectProgram;

pub struct LintedProject {
    program: SubjectProgram,
}

impl LintedProject {
    const PROJECT_FILE: &'static str = "project.knv";
    const PROJECT: &'static str = "(defproject agree (lints (needless-type warn)))\n";
    const SOURCES: &'static str = "src";
    const ENTRY: &'static str = "main.knv";

    pub fn new(program: SubjectProgram) -> Self {
        Self { program }
    }

    pub fn into_subject(self) -> SubjectProgram {
        let project = (PathBuf::from(Self::PROJECT_FILE), Self::PROJECT.to_string());
        let sources =
            (self.program.files.iter()).map(|(path, text)| (self.source_path(path), text.clone()));
        SubjectProgram {
            files: std::iter::once(project).chain(sources).collect(),
            entry: self.source_path(&self.program.entry),
            ..self.program
        }
    }

    fn source_path(&self, path: &Path) -> PathBuf {
        let file = if path == self.program.entry {
            Path::new(Self::ENTRY)
        } else {
            path
        };
        Path::new(Self::SOURCES).join(file)
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::LintedProject;
    use crate::subject_program::SubjectProgram;

    #[test]
    fn puts_every_source_under_a_project_that_turns_the_lint_on() {
        let mut program = SubjectProgram::of_entry(
            "seed-1".to_string(),
            PathBuf::from("seed-1.knv"),
            "(defn main () (println 1))".to_string(),
        );
        (program.files).push((PathBuf::from("shapes/round.knv"), "(export)".to_string()));
        let project = LintedProject::new(program).into_subject();
        assert_eq!(project.entry, Path::new("src/main.knv"));
        assert_eq!(project.entry_text(), "(defn main () (println 1))");
        assert_eq!(
            project.text_of(Path::new("src/shapes/round.knv")),
            Some("(export)")
        );
        let settings = project.text_of(Path::new("project.knv"));
        assert!(settings.is_some_and(|text| text.contains("needless-type warn")));
    }
}
