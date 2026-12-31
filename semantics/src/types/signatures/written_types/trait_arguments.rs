use rustc_hash::FxHashSet;

use crate::core::{BindingId, CoreModule, TypeExpr, TypeExprKind};
use crate::types::reached_traits::{ReachedDeclaration, ReachedTraits};

#[derive(Default)]
pub(in crate::types) struct TraitArguments {
    traits: FxHashSet<BindingId>,
}

impl TraitArguments {
    pub(in crate::types) fn record_written(
        &mut self,
        modules: &[CoreModule],
        reached: &ReachedTraits,
    ) {
        for ReachedDeclaration { declaration, .. } in reached.declarations(modules) {
            if (declaration.implementors.get().iter())
                .any(|entry| Self::entry_uses_with(&entry.implementor))
            {
                self.record(declaration.binding);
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

    pub(in crate::types) fn record(&mut self, trait_binding: BindingId) {
        self.traits.insert(trait_binding);
    }

    pub(in crate::types) fn takes_argument(&self, trait_binding: BindingId) -> bool {
        self.traits.contains(&trait_binding)
    }
}

#[cfg(test)]
mod tests {
    use super::TraitArguments;
    use crate::core::BindingId;
    use crate::typed_fixtures::TypedSource;
    use crate::types::program::DefinitionGraph;

    struct ArgumentFixture;

    impl ArgumentFixture {
        const LISTED: BindingId = BindingId::from_index(0);
        const DRAWN: BindingId = BindingId::from_index(1);

        fn arguments() -> TraitArguments {
            let mut arguments = TraitArguments::default();
            arguments.record(Self::LISTED);
            arguments
        }
    }

    #[test]
    fn a_trait_recorded_with_an_argument_takes_one() {
        let arguments = ArgumentFixture::arguments();
        assert!(arguments.takes_argument(ArgumentFixture::LISTED));
    }

    #[test]
    fn a_trait_recorded_without_an_argument_takes_none() {
        let arguments = ArgumentFixture::arguments();
        assert!(!arguments.takes_argument(ArgumentFixture::DRAWN));
    }

    struct RecordedTraitFixture {
        source: TypedSource,
        arguments: TraitArguments,
    }

    impl RecordedTraitFixture {
        fn record(text: &str) -> Self {
            let source = TypedSource::expand(text);
            let graph = DefinitionGraph::of(source.program());
            let mut arguments = TraitArguments::default();
            arguments.record_written(&source.program().modules, graph.reach().traits());
            Self { source, arguments }
        }

        fn takes_argument(&self, name: &str) -> bool {
            (self.arguments).takes_argument(self.source.binding_named(name))
        }
    }

    #[test]
    fn a_trait_with_an_implementor_written_with_with_takes_an_argument() {
        let fixture = RecordedTraitFixture::record(
            "(use kernel rust-trait)\n(rust-trait comparable \"PartialEq\"\n  i64\n  (with i64 i64))\n\n(def same?\n  (rust \"{&0} == {&1}\"\n    (where ((a (comparable b)) b)\n      (fn (a b) bool))))\n",
        );
        assert!(fixture.takes_argument("comparable"));
    }

    #[test]
    fn a_trait_with_a_where_implementor_written_with_with_takes_an_argument() {
        let fixture = RecordedTraitFixture::record(
            "(use kernel rust-trait)\n(rust-trait comparable \"PartialEq\"\n  i64\n  (where ((a (comparable b)) b)\n    (with (ref a) (ref b))))\n\n(def same?\n  (rust \"{&0} == {&1}\"\n    (where ((a (comparable b)) b)\n      (fn (a b) bool))))\n",
        );
        assert!(fixture.takes_argument("comparable"));
    }

    #[test]
    fn a_trait_with_no_implementor_written_with_with_takes_no_argument() {
        let fixture = RecordedTraitFixture::record(
            "(use kernel rust-trait)\n(rust-trait shown \"Display\"\n  i64\n  (where ((a shown)) (ref a)))\n\n(def show\n  (rust \"{0}\"\n    (where ((a shown))\n      (fn (a) string))))\n",
        );
        assert!(!fixture.takes_argument("shown"));
    }
}
