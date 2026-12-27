use super::built_prelude::BuiltPrelude;
use crate::diagnostic::Diagnostic;
use crate::project::{LintLevel, LintTable, ProjectReader};
use crate::reader::Reader;
use crate::source::{SourceMap, Span};

pub struct PreludeLints {
    table: LintTable,
}

impl PreludeLints {
    const PROJECT_FILE: &str = "tests/fixtures/lint/prelude/project.knv";
    const PROJECT_TEXT: &str = include_str!("../../tests/fixtures/lint/prelude/project.knv");

    pub fn read() -> Self {
        let mut sources = SourceMap::default();
        let source = sources.add(Self::PROJECT_FILE, Self::PROJECT_TEXT);
        let forms = Reader::new(sources.file(source))
            .read()
            .expect("the prelude's project file reads");
        let file = Span::new(source, 0..Self::PROJECT_TEXT.len());
        let project = ProjectReader::new(&BuiltPrelude::project_vocabulary())
            .read(&forms, file)
            .expect("the prelude's project file is a project");
        Self {
            table: project.lints,
        }
    }

    pub fn allow(&self, warning: &Diagnostic) -> bool {
        self.table.settings().any(|(code, setting)| {
            setting.level == LintLevel::Allow && warning.code() == Some(code)
        })
    }
}
