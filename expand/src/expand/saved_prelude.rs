mod entry_source;
mod lone_prelude_module;
mod project_file_module;
mod reached_rules;
mod rule_entries;
mod rule_entry;
mod rule_global;
mod saved_rules;
mod undefined_read;

use super::MacroRuntime;
use super::prelude_state::{PreludeState, UnreadablePrelude};
use crate::core::ModulePath;
use crate::modules::{EmbeddedModules, ModuleSources};
use crate::project::{LintDefaults, ProjectVocabulary};
use lone_prelude_module::LonePreludeModule;
use project_file_module::ProjectFileModule;
pub use rule_entries::RuleEntries;
pub use rule_entry::RuleEntry;
pub use rule_global::RuleGlobal;
use saved_rules::RuleTables;
pub use saved_rules::SavedRules;

pub struct SavedPrelude;

#[derive(serde::Serialize, serde::Deserialize)]
struct SavedSections<'s> {
    vocabulary: &'s [u8],
    rules: &'s [u8],
    state: &'s [u8],
}

impl SavedPrelude {
    pub fn build(runtime: &dyn MacroRuntime) -> Vec<u8> {
        let lint = Self::lint_module(runtime);
        Self::encoded_sections(&lint, &lint, runtime)
    }

    pub fn build_with_rules(
        module_sources: ModuleSources,
        path: &ModulePath,
        runtime: &dyn MacroRuntime,
    ) -> Vec<u8> {
        let rules = LonePreludeModule::expanded_from(module_sources, path, runtime);
        Self::encoded_sections(&Self::lint_module(runtime), &rules, runtime)
    }

    fn lint_module(runtime: &dyn MacroRuntime) -> LonePreludeModule {
        LonePreludeModule::expanded(&ModulePath::new(EmbeddedModules::LINT), runtime)
    }

    fn encoded_sections(
        defaults: &LonePreludeModule,
        rules: &LonePreludeModule,
        runtime: &dyn MacroRuntime,
    ) -> Vec<u8> {
        let sections = SavedSections {
            vocabulary: &Self::encoded(&Self::vocabulary_with_defaults(defaults, runtime)),
            rules: &Self::encoded(&RuleTables::of(rules)),
            state: &PreludeState::build(runtime).save(),
        };
        Self::encoded(&sections)
    }

    fn vocabulary_with_defaults(
        lint: &LonePreludeModule,
        runtime: &dyn MacroRuntime,
    ) -> ProjectVocabulary {
        ProjectFileModule::expanded(runtime)
            .names()
            .with_lint_defaults(&lint.notes(LintDefaults::NOTE))
            .unwrap_or_else(|problem| panic!("{}", problem.message(lint)))
    }

    fn encoded(section: &impl serde::Serialize) -> Vec<u8> {
        postcard::to_allocvec(section).expect("a section of the saved prelude serializes")
    }

    pub fn state(saved: &'static [u8]) -> Result<PreludeState, UnreadablePrelude> {
        PreludeState::load(Self::sections(saved)?.state)
    }

    pub fn project_vocabulary(
        saved: &'static [u8],
    ) -> Result<ProjectVocabulary, UnreadablePrelude> {
        postcard::from_bytes(Self::sections(saved)?.vocabulary).map_err(UnreadablePrelude)
    }

    pub fn rules(saved: &'static [u8]) -> Result<SavedRules, UnreadablePrelude> {
        postcard::from_bytes(Self::sections(saved)?.rules).map_err(UnreadablePrelude)
    }

    fn sections(saved: &'static [u8]) -> Result<SavedSections<'static>, UnreadablePrelude> {
        postcard::from_bytes(saved).map_err(UnreadablePrelude)
    }
}

#[cfg(test)]
mod tests {
    use super::SavedPrelude;
    use crate::diagnostic::DiagnosticCode;
    use crate::expand::FixtureRuntime;
    use crate::project::{DependencySection, LintLevel, Section};

    #[test]
    fn the_saved_vocabulary_holds_the_default_level_that_prelude_lint_states() {
        let saved = SavedPrelude::build(&FixtureRuntime).leak();
        let vocabulary =
            SavedPrelude::project_vocabulary(saved).expect("the saved vocabulary loads");
        assert_eq!(
            vocabulary
                .lints()
                .level_of(&DiagnosticCode::NEEDLESS_TYPE, None),
            LintLevel::Allow
        );
    }

    #[test]
    fn a_garbled_saved_prelude_is_unreadable() {
        let garbled: &'static [u8] = vec![0xff; 4].leak();
        assert!(SavedPrelude::state(garbled).is_err());
        assert!(SavedPrelude::project_vocabulary(garbled).is_err());
        assert!(SavedPrelude::rules(garbled).is_err());
    }

    #[test]
    fn the_saved_prelude_reads_back_each_section() {
        let saved = SavedPrelude::build(&FixtureRuntime).leak();
        assert!(SavedPrelude::state(saved).is_ok());
        assert!(SavedPrelude::project_vocabulary(saved).is_ok());
        assert!(SavedPrelude::rules(saved).is_ok());
    }

    #[test]
    fn two_builds_of_the_saved_prelude_match() {
        assert!(
            SavedPrelude::build(&FixtureRuntime) == SavedPrelude::build(&FixtureRuntime),
            "the two builds differ"
        );
    }

    #[test]
    fn the_prelude_names_its_project_head_and_each_section() {
        let saved = SavedPrelude::build(&FixtureRuntime).leak();
        let vocabulary =
            SavedPrelude::project_vocabulary(saved).expect("the saved vocabulary loads");
        assert_eq!(vocabulary.head(), "defproject");
        let sections = [
            Section::Dependency(DependencySection::Libraries),
            Section::Dependency(DependencySection::Dependencies),
            Section::Dependency(DependencySection::DevDependencies),
            Section::Lints,
            Section::ExportedTasks,
        ];
        let names = sections.map(|section| vocabulary.section_name(section));
        assert_eq!(
            names,
            [
                "libraries",
                "dependencies",
                "dev-dependencies",
                "lints",
                "exported-tasks"
            ]
        );
    }
}
