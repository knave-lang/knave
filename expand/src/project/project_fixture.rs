use super::level_words::LevelWords;
use super::lint_defaults::LintDefaultEntries;
use super::section_names::SectionNames;
use super::{LintLevel, Project, ProjectNames, ProjectReader, ProjectVocabulary};
use crate::diagnostic::Diagnostics;
use crate::reader::Reader;
use crate::source::{SourceMap, Span};

pub struct ProjectFixture;

impl ProjectFixture {
    const LINT_DEFAULTS: &str =
        "(needless-type allow 15) (needless-derive allow) (unreachable-arm deny 9)";

    pub fn read(text: &str) -> Result<Project, Diagnostics> {
        let mut sources = SourceMap::default();
        let source = sources.add("project", text);
        let forms = Reader::new(sources.file(source))
            .read()
            .expect("the text reads");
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
        ProjectNames::new("defproject".to_string(), sections, levels)
            .with_lint_defaults(&LintDefaultEntries::completed_notes(
                Self::LINT_DEFAULTS,
                "deny",
            ))
            .expect("the lint defaults read")
    }
}
