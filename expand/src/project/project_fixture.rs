use super::level_words::LevelWords;
use super::section_names::SectionNames;
use super::{LintLevel, Project, ProjectReader, ProjectVocabulary};
use crate::diagnostic::Diagnostics;
use crate::reader::Reader;
use crate::source::{SourceMap, Span};

pub struct ProjectFixture;

impl ProjectFixture {
    pub fn read(text: &str) -> Result<Project, Diagnostics> {
        let mut sources = SourceMap::default();
        let source = sources.add("project", text);
        let forms = Reader::new(sources.file(source))
            .read()
            .expect("the project reads");
        let file = Span::new(source, 0..text.len());
        ProjectReader::new(&Self::vocabulary()).read(&forms, file)
    }

    fn vocabulary() -> ProjectVocabulary {
        let sections = SectionNames {
            libraries: "libraries".to_string(),
            dependencies: "dependencies".to_string(),
            dev_dependencies: "dev-dependencies".to_string(),
            lints: "lints".to_string(),
            exported_tasks: "exported-tasks".to_string(),
        };
        let levels = LevelWords::new(
            LintLevel::ALL
                .into_iter()
                .zip(["allow", "warn", "deny"])
                .map(|(level, word)| (level, word.to_string()))
                .collect(),
        );
        ProjectVocabulary::new("defproject".to_string(), sections, levels)
    }
}
