use super::level_words::LevelWords;
use super::section_names::SectionNames;
use super::{LintLevel, Project, ProjectReader, ProjectVocabulary};
use crate::diagnostic::{CodeStage, Diagnostics};
use crate::reader::{Form, Reader};
use crate::source::{SourceId, SourceMap, Span};

pub struct ProjectFixture;

impl ProjectFixture {
    const THRESHOLD_DEFAULTS: [(&str, &str); 2] = [
        ("needless-type", "(needless-type allow 15)"),
        ("unreachable-arm", "(unreachable-arm deny 9)"),
    ];

    pub fn read(text: &str) -> Result<Project, Diagnostics> {
        let mut sources = SourceMap::default();
        let source = sources.add("project", text);
        let forms = Self::forms(&sources, source);
        let file = Span::new(source, 0..text.len());
        ProjectReader::new(&Self::vocabulary()).read(&forms, file)
    }

    fn forms(sources: &SourceMap, source: SourceId) -> Vec<Form> {
        Reader::new(sources.file(source))
            .read()
            .expect("the text reads")
    }

    fn lint_defaults() -> Vec<Form> {
        let mut sources = SourceMap::default();
        let source = sources.add("lint", Self::lint_default_entries());
        Self::forms(&sources, source)
    }

    fn lint_default_entries() -> String {
        CodeStage::LINTS
            .names()
            .iter()
            .map(|lint| Self::lint_default_entry(lint))
            .collect()
    }

    fn lint_default_entry(lint: &str) -> String {
        Self::THRESHOLD_DEFAULTS
            .into_iter()
            .find(|(name, _)| *name == lint)
            .map_or_else(|| format!("({lint} deny)"), |(_, entry)| entry.to_string())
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
            .with_lint_defaults(&Self::lint_defaults())
            .expect("the lint defaults read")
    }
}
