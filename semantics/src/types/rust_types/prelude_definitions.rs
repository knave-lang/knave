use rustc_hash::FxHashSet;

use crate::core::{BindingArena, BindingId, CoreModule};
use crate::expand::PendingDefinitions;
use crate::modules::ModuleSources;
use crate::types::template_author::TemplateAuthor;

#[derive(Default)]
pub(in crate::types) struct PreludeDefinitions {
    definitions: FxHashSet<BindingId>,
}

impl PreludeDefinitions {
    pub(in crate::types) fn record_prelude(
        &mut self,
        modules: &[CoreModule],
        saved: &PendingDefinitions,
    ) {
        let defined = modules
            .iter()
            .filter(|module| ModuleSources::is_prelude(&module.path))
            .flat_map(CoreModule::definitions)
            .map(|(binding, _)| binding);
        self.definitions = defined.chain(saved.saved_bindings()).collect();
    }

    pub(in crate::types) fn prelude_defines_value(
        &self,
        name: &str,
        bindings: &BindingArena,
    ) -> bool {
        self.definitions
            .iter()
            .any(|binding| bindings.get(*binding).name() == name)
    }

    pub(in crate::types) fn template_author(&self, binding: BindingId) -> TemplateAuthor {
        TemplateAuthor::of(binding, &self.definitions)
    }
}

#[cfg(test)]
mod tests {
    use super::PreludeDefinitions;
    use crate::typed_fixtures::TypedSource;
    use crate::types::template_author::TemplateAuthor;

    struct RecordedPreludeFixture {
        source: TypedSource,
        definitions: PreludeDefinitions,
    }

    impl RecordedPreludeFixture {
        const PROGRAM: &str = "(defn pick (kept) kept)\n";
        const PRELUDE_VALUE: &str = "sum";
        const USER_VALUE: &str = "pick";

        fn record(source: TypedSource) -> Self {
            let program = source.program();
            let mut definitions = PreludeDefinitions::default();
            definitions.record_prelude(&program.modules, &program.pending_definitions);
            Self {
                source,
                definitions,
            }
        }

        fn defines(&self, name: &str) -> bool {
            (self.definitions).prelude_defines_value(name, &self.source.program().bindings)
        }

        fn author(&self, name: &str) -> TemplateAuthor {
            (self.definitions).template_author(self.source.binding_named(name))
        }
    }

    #[test]
    fn the_prelude_records_its_expanded_definitions() {
        let fixture =
            RecordedPreludeFixture::record(TypedSource::expand(RecordedPreludeFixture::PROGRAM));
        assert!(fixture.defines(RecordedPreludeFixture::PRELUDE_VALUE));
    }

    #[test]
    fn the_prelude_records_its_saved_definitions() {
        let fixture = RecordedPreludeFixture::record(TypedSource::expand_on_a_loaded_prelude(
            RecordedPreludeFixture::PROGRAM,
        ));
        assert!(fixture.defines(RecordedPreludeFixture::PRELUDE_VALUE));
    }

    #[test]
    fn the_prelude_records_no_user_definition() {
        let fixture =
            RecordedPreludeFixture::record(TypedSource::expand(RecordedPreludeFixture::PROGRAM));
        assert!(!fixture.defines(RecordedPreludeFixture::USER_VALUE));
    }

    #[test]
    fn a_prelude_definition_authors_its_template() {
        let fixture =
            RecordedPreludeFixture::record(TypedSource::expand(RecordedPreludeFixture::PROGRAM));
        let author = fixture.author(RecordedPreludeFixture::PRELUDE_VALUE);
        assert_eq!(author, TemplateAuthor::Prelude);
    }

    #[test]
    fn a_user_definition_authors_its_template() {
        let fixture =
            RecordedPreludeFixture::record(TypedSource::expand(RecordedPreludeFixture::PROGRAM));
        let author = fixture.author(RecordedPreludeFixture::USER_VALUE);
        assert_eq!(author, TemplateAuthor::User);
    }
}
