use std::path::{Path, PathBuf};

use crate::subject_program::SubjectProgram;

pub struct DeclaredProgram<'a> {
    program: &'a SubjectProgram,
    signatures: &'a str,
}

impl<'a> DeclaredProgram<'a> {
    const PROJECT_FILE: &'static str = "project.knv";
    const PROJECT: &'static str = "(defproject agree (lints (needless-type warn)))\n";
    const SOURCES: &'static str = "src";
    const ENTRY: &'static str = "main.knv";
    const DECLARATION: &'static str = "(type ";
    const FUNCTION: &'static str = "(defn ";

    pub fn new(program: &'a SubjectProgram, signatures: &'a str) -> Self {
        Self {
            program,
            signatures,
        }
    }

    pub fn as_project(&self) -> SubjectProgram {
        let declared = self.program.with_entry_text(self.entry_text());
        let project = (PathBuf::from(Self::PROJECT_FILE), Self::PROJECT.to_string());
        let sources = declared
            .files
            .iter()
            .map(|(path, text)| (self.source_path(path), text.clone()));
        SubjectProgram {
            files: std::iter::once(project).chain(sources).collect(),
            entry: self.source_path(&declared.entry),
            ..declared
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

    fn entry_text(&self) -> String {
        let written = self.program.entry_text();
        let inferred = self
            .inferred_declarations()
            .filter(|declaration| Self::is_missing_from(written, declaration));
        std::iter::once(written)
            .chain(inferred)
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn inferred_declarations(&self) -> impl Iterator<Item = &'a str> {
        let starts: Vec<usize> = self
            .signatures
            .match_indices(Self::DECLARATION)
            .map(|(start, _)| start)
            .filter(|start| *start == 0 || self.signatures[..*start].ends_with('\n'))
            .collect();
        let ends = starts.iter().copied().skip(1);
        let ends: Vec<usize> = ends.chain([self.signatures.len()]).collect();
        let signatures = self.signatures;
        starts
            .into_iter()
            .zip(ends)
            .map(move |(start, end)| signatures[start..end].trim_end())
    }

    fn is_missing_from(written: &str, declaration: &str) -> bool {
        let name = declaration[Self::DECLARATION.len()..]
            .split_whitespace()
            .next()
            .unwrap_or_default();
        Self::holds(written, Self::FUNCTION, name) && !Self::holds(written, Self::DECLARATION, name)
    }

    fn holds(written: &str, head: &str, name: &str) -> bool {
        written
            .lines()
            .filter_map(|line| line.strip_prefix(head))
            .any(|rest| rest.split_whitespace().next() == Some(name))
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::DeclaredProgram;
    use crate::subject_program::SubjectProgram;

    struct DeclaredFixture;

    impl DeclaredFixture {
        const WRITTEN: &str = "(type kept (fn (int) int))\n(defn kept (x) x)\n(defn added (x) (kept x))\n(defn main () (added 1))\n";
        const SIGNATURES: &str = "(type kept (fn (int) int))\n(type added\n  (fn (int) int))\n(type made-by-a-macro (fn () unit))\n";

        fn project() -> SubjectProgram {
            let mut program = SubjectProgram::of_entry(
                "seed-1".to_string(),
                PathBuf::from("seed-1.knv"),
                Self::WRITTEN.to_string(),
            );
            program
                .files
                .push((PathBuf::from("shapes/round.knv"), "(export)".to_string()));
            DeclaredProgram::new(&program, Self::SIGNATURES).as_project()
        }
    }

    #[test]
    fn adds_the_signature_of_each_function_that_has_no_declaration() {
        let project = DeclaredFixture::project();
        assert_eq!(
            project.entry_text(),
            format!(
                "{}\n(type added\n  (fn (int) int))",
                DeclaredFixture::WRITTEN
            )
        );
    }

    #[test]
    fn puts_every_source_under_a_project_that_turns_the_lint_on() {
        let project = DeclaredFixture::project();
        assert_eq!(project.entry, Path::new("src/main.knv"));
        assert_eq!(
            project.text_of(Path::new("src/shapes/round.knv")),
            Some("(export)")
        );
        let settings = project.text_of(Path::new("project.knv"));
        assert!(settings.is_some_and(|text| text.contains("needless-type warn")));
    }
}
