use rustc_hash::{FxHashMap, FxHashSet};

use super::reached_traits::{ReachedDeclaration, ReachedTraits};
use super::selfless_methods::SelflessMethods;
use super::template_author::TemplateAuthor;
use crate::core::{BindingArena, BindingId, CoreModule, TypeExpr, TypeExprKind};
use crate::expand::PendingDefinitions;
use crate::modules::ModuleSources;

#[derive(Default)]
pub(super) struct CheckingFacts {
    pub(super) prelude_definitions: FxHashSet<BindingId>,
    pub(super) written_parameters: FxHashMap<BindingId, Vec<bool>>,
    pub(super) trait_arguments: FxHashSet<BindingId>,
    pub(super) selfless_methods: SelflessMethods,
}

impl CheckingFacts {
    pub(super) fn takes_argument(&self, trait_binding: BindingId) -> bool {
        self.trait_arguments.contains(&trait_binding)
    }

    pub(super) fn prelude_defines_value(&self, name: &str, bindings: &BindingArena) -> bool {
        self.prelude_definitions
            .iter()
            .any(|binding| bindings.get(*binding).name() == name)
    }

    pub(super) fn record_prelude(&mut self, modules: &[CoreModule], saved: &PendingDefinitions) {
        let defined = modules
            .iter()
            .filter(|module| ModuleSources::is_prelude(&module.path))
            .flat_map(CoreModule::definitions)
            .map(|(binding, _)| binding);
        self.prelude_definitions = defined.chain(saved.saved_bindings()).collect();
    }

    pub(super) fn record_trait_arguments(
        &mut self,
        modules: &[CoreModule],
        reached: &ReachedTraits,
    ) {
        for ReachedDeclaration { declaration, .. } in reached.declarations(modules) {
            if (declaration.implementors.get().iter())
                .any(|entry| Self::entry_uses_with(&entry.implementor))
            {
                self.trait_arguments.insert(declaration.binding);
            }
        }
    }

    fn entry_uses_with(entry: &TypeExpr) -> bool {
        match entry.kind() {
            TypeExprKind::With(..) => true,
            TypeExprKind::Where(_, inner) => Self::entry_uses_with(inner),
            _ => false,
        }
    }

    pub(super) fn template_author(&self, binding: BindingId) -> TemplateAuthor {
        TemplateAuthor::of(binding, &self.prelude_definitions)
    }

    pub(super) fn written_at(&self, callee: BindingId, position: usize) -> bool {
        self.written_parameters
            .get(&callee)
            .and_then(|written| written.get(position))
            .copied()
            .unwrap_or(true)
    }

    pub(super) fn written_parameter_count(&self, callee: BindingId) -> usize {
        self.written_parameters.get(&callee).map_or(0, Vec::len)
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::{FxHashMap, FxHashSet};

    use super::CheckingFacts;
    use crate::core::{BindingArena, BindingId, BindingInfo, BindingKind, ModuleId};
    use crate::types::TypedSource;
    use crate::types::graph::DefinitionGraph;
    use crate::types::template_author::TemplateAuthor;

    struct SignatureFixture {
        bindings: BindingArena,
        facts: CheckingFacts,
    }

    impl SignatureFixture {
        const WRITTEN: usize = 0;
        const UNWRITTEN: usize = 1;
        const PRELUDE_VALUE: &str = "sum";
        const USER_VALUE: &str = "pick";

        fn new() -> Self {
            let mut bindings = BindingArena::default();
            let sum = Self::global(&mut bindings, Self::PRELUDE_VALUE);
            let pick = Self::global(&mut bindings, Self::USER_VALUE);
            let facts = CheckingFacts {
                prelude_definitions: FxHashSet::from_iter([sum]),
                written_parameters: FxHashMap::from_iter([(pick, vec![true, false])]),
                ..CheckingFacts::default()
            };
            Self { bindings, facts }
        }

        fn global(bindings: &mut BindingArena, name: &str) -> BindingId {
            bindings.add(BindingInfo::new(
                name.into(),
                BindingKind::Global(ModuleId::new(0)),
                None,
            ))
        }

        fn pick(&self) -> BindingId {
            self.named(Self::USER_VALUE)
        }

        fn sum(&self) -> BindingId {
            self.named(Self::PRELUDE_VALUE)
        }

        fn named(&self, name: &str) -> BindingId {
            self.bindings
                .ids()
                .find(|binding| self.bindings.get(*binding).name() == name)
                .expect("the fixture adds the name")
        }
    }

    #[test]
    fn a_parameter_with_a_written_type_is_written() {
        let fixture = SignatureFixture::new();
        assert!(
            fixture
                .facts
                .written_at(fixture.pick(), SignatureFixture::WRITTEN)
        );
    }

    #[test]
    fn a_parameter_without_a_written_type_is_not_written() {
        let fixture = SignatureFixture::new();
        assert!(
            !fixture
                .facts
                .written_at(fixture.pick(), SignatureFixture::UNWRITTEN)
        );
    }

    #[test]
    fn a_function_with_no_recorded_parameters_counts_them_as_written() {
        let fixture = SignatureFixture::new();
        assert!(
            fixture
                .facts
                .written_at(fixture.sum(), SignatureFixture::WRITTEN)
        );
    }

    #[test]
    fn the_written_parameters_are_counted() {
        let fixture = SignatureFixture::new();
        assert_eq!(fixture.facts.written_parameter_count(fixture.pick()), 2);
    }

    #[test]
    fn the_prelude_defines_its_values() {
        let fixture = SignatureFixture::new();
        assert!(
            fixture
                .facts
                .prelude_defines_value(SignatureFixture::PRELUDE_VALUE, &fixture.bindings)
        );
    }

    #[test]
    fn the_prelude_does_not_define_a_user_value() {
        let fixture = SignatureFixture::new();
        assert!(
            !fixture
                .facts
                .prelude_defines_value(SignatureFixture::USER_VALUE, &fixture.bindings)
        );
    }

    struct ArgumentFixture;

    impl ArgumentFixture {
        const LISTED: BindingId = BindingId::from_index(0);
        const DRAWN: BindingId = BindingId::from_index(1);

        fn facts() -> CheckingFacts {
            CheckingFacts {
                trait_arguments: FxHashSet::from_iter([Self::LISTED]),
                ..CheckingFacts::default()
            }
        }
    }

    #[test]
    fn a_trait_recorded_with_an_argument_takes_one() {
        let facts = ArgumentFixture::facts();
        assert!(facts.takes_argument(ArgumentFixture::LISTED));
    }

    #[test]
    fn a_trait_recorded_without_an_argument_takes_none() {
        let facts = ArgumentFixture::facts();
        assert!(!facts.takes_argument(ArgumentFixture::DRAWN));
    }

    struct RecordedTraitFixture {
        source: TypedSource,
        facts: CheckingFacts,
    }

    impl RecordedTraitFixture {
        fn record(text: &str) -> Self {
            let source = TypedSource::expand(text);
            let graph = DefinitionGraph::of(source.program());
            let mut facts = CheckingFacts::default();
            facts.record_trait_arguments(&source.program().modules, graph.reach().traits());
            Self { source, facts }
        }

        fn takes_argument(&self, name: &str) -> bool {
            (self.facts).takes_argument(self.source.binding_named(name))
        }
    }

    #[test]
    fn a_trait_with_an_implementor_written_with_with_takes_an_argument() {
        let fixture = RecordedTraitFixture::record(
            "(rust-trait comparable \"PartialEq\"\n  i64\n  (with i64 i64))\n\n(def same?\n  (rust \"{&0} == {&1}\"\n    (where ((a (comparable b)) b)\n      (fn (a b) bool))))\n",
        );
        assert!(fixture.takes_argument("comparable"));
    }

    #[test]
    fn a_trait_with_a_where_implementor_written_with_with_takes_an_argument() {
        let fixture = RecordedTraitFixture::record(
            "(rust-trait comparable \"PartialEq\"\n  i64\n  (where ((a (comparable b)) b)\n    (with (ref a) (ref b))))\n\n(def same?\n  (rust \"{&0} == {&1}\"\n    (where ((a (comparable b)) b)\n      (fn (a b) bool))))\n",
        );
        assert!(fixture.takes_argument("comparable"));
    }

    #[test]
    fn a_trait_with_no_implementor_written_with_with_takes_no_argument() {
        let fixture = RecordedTraitFixture::record(
            "(rust-trait shown \"Display\"\n  i64\n  (where ((a shown)) (ref a)))\n\n(def show\n  (rust \"{0}\"\n    (where ((a shown))\n      (fn (a) string))))\n",
        );
        assert!(!fixture.takes_argument("shown"));
    }

    struct RecordedPreludeFixture {
        source: TypedSource,
        facts: CheckingFacts,
    }

    impl RecordedPreludeFixture {
        const PROGRAM: &str = "(defn pick (kept) kept)\n";
        const PRELUDE_VALUE: &str = "sum";
        const USER_VALUE: &str = "pick";

        fn record(source: TypedSource) -> Self {
            let program = source.program();
            let mut facts = CheckingFacts::default();
            facts.record_prelude(&program.modules, &program.pending_definitions);
            Self { source, facts }
        }

        fn defines(&self, name: &str) -> bool {
            (self.facts).prelude_defines_value(name, &self.source.program().bindings)
        }

        fn author(&self, name: &str) -> TemplateAuthor {
            (self.facts).template_author(self.source.binding_named(name))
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
