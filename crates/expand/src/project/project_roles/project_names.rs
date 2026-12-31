use crate::project::level_words::LevelWords;
use crate::project::lint_defaults::{LintDefaultProblem, LintDefaults};
use crate::project::lint_vocabulary::LintVocabulary;
use crate::project::section_names::SectionNames;
use crate::project::vocabulary::ProjectVocabulary;
use crate::reader::Form;

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ProjectNames {
    head: String,
    sections: SectionNames,
    levels: LevelWords,
}

impl ProjectNames {
    pub(in crate::project) fn new(
        head: String,
        sections: SectionNames,
        levels: LevelWords,
    ) -> Self {
        Self {
            head,
            sections,
            levels,
        }
    }

    pub(crate) fn with_lint_defaults(
        self,
        notes: &[Form],
    ) -> Result<ProjectVocabulary, LintDefaultProblem> {
        let defaults = LintDefaults::read(notes, &self.levels)?;
        let lints = LintVocabulary::new(self.levels, defaults);
        Ok(ProjectVocabulary::new(self.head, self.sections, lints))
    }
}
