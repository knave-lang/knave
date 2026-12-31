use std::sync::OnceLock;

use crate::expand::{PreludeState, SavedPrelude, SavedRules};
use crate::format::{DocstringSyntax, SourceFormatter};
use crate::project::ProjectVocabulary;

pub struct EmbeddedPrelude;

impl EmbeddedPrelude {
    const SAVED: &'static [u8] = include_bytes!(env!("PRELUDE_STATE"));

    pub fn state() -> PreludeState {
        SavedPrelude::state(Self::SAVED).expect("the embedded prelude state loads")
    }

    pub fn project_vocabulary() -> &'static ProjectVocabulary {
        static VOCABULARY: OnceLock<ProjectVocabulary> = OnceLock::new();
        VOCABULARY.get_or_init(|| {
            SavedPrelude::project_vocabulary(Self::SAVED)
                .expect("the embedded project vocabulary loads")
        })
    }

    pub fn lint_rules() -> SavedRules {
        SavedPrelude::rules(Self::SAVED).expect("the embedded lint rules load")
    }

    pub fn source_formatter() -> SourceFormatter {
        SourceFormatter::new(DocstringSyntax::of_prelude(&Self::state()))
    }
}

#[cfg(test)]
mod tests {
    use super::EmbeddedPrelude;
    use crate::expand::RuleGlobal;

    #[test]
    fn the_embedded_prelude_holds_each_lint_entry_expanded() {
        let rules = EmbeddedPrelude::lint_rules();
        for entry in rules.entries().bindings() {
            assert!(matches!(
                rules.global(entry),
                Some(RuleGlobal::Definition(_))
            ));
        }
    }
}
