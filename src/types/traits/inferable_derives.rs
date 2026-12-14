use super::derive_catalog::DeriveCatalog;
use super::derived_trait::DerivedTrait;
use super::structural_trait::StructuralTrait;
use crate::core::{BindingId, CoreModule, StructDerives};

pub struct InferableDerives {
    given: Vec<BindingId>,
    added_unseen: Vec<BindingId>,
}

impl InferableDerives {
    const UNSEEN_WHEN_ADDED: [&'static str; 2] = ["Eq", "Hash"];

    pub fn of(modules: &[CoreModule], structural: &[StructuralTrait]) -> Self {
        Self::in_catalog(&DeriveCatalog::of(modules, structural))
    }

    fn in_catalog(catalog: &DeriveCatalog) -> Self {
        let bindings_where = |keep: fn(DerivedTrait) -> bool| {
            catalog
                .entries()
                .iter()
                .filter(|entry| keep(entry.derived))
                .map(|entry| entry.binding)
                .collect()
        };
        Self {
            given: bindings_where(Self::is_given),
            added_unseen: bindings_where(Self::is_unseen_when_added),
        }
    }

    fn is_given(derived: DerivedTrait) -> bool {
        match derived {
            DerivedTrait::Written(name) => StructDerives::INFERRED.contains(&name),
            DerivedTrait::Structural => true,
        }
    }

    fn is_unseen_when_added(derived: DerivedTrait) -> bool {
        match derived {
            DerivedTrait::Written(name) => Self::UNSEEN_WHEN_ADDED.contains(&name),
            DerivedTrait::Structural => true,
        }
    }

    pub fn gives(&self, trait_binding: BindingId) -> bool {
        self.given.contains(&trait_binding)
    }

    pub fn adds_unseen(&self, trait_binding: BindingId) -> bool {
        self.added_unseen.contains(&trait_binding)
    }
}

#[cfg(test)]
mod tests {
    use super::InferableDerives;
    use crate::types::declarations::DeclarationsFixture;

    struct InferableFixture {
        declarations: DeclarationsFixture,
        inferable: InferableDerives,
    }

    impl InferableFixture {
        fn new() -> Self {
            let declarations = DeclarationsFixture::new("(struct point)\n(defn main () (do))");
            let inferable = InferableDerives::in_catalog(&declarations.derive_catalog());
            Self {
                declarations,
                inferable,
            }
        }

        fn gives(&self, name: &str) -> bool {
            self.inferable.gives(self.declarations.trait_named(name))
        }

        fn adds_unseen(&self, name: &str) -> bool {
            self.inferable
                .adds_unseen(self.declarations.trait_named(name))
        }
    }

    #[test]
    fn inference_gives_its_rust_derives_and_every_structural_trait() {
        let fixture = InferableFixture::new();
        assert!(fixture.gives("clone"));
        assert!(fixture.gives("copy"));
        assert!(fixture.gives("show"));
    }

    #[test]
    fn inference_never_gives_debug_or_an_order() {
        let fixture = InferableFixture::new();
        for name in ["debug", "partial-ord", "ord"] {
            assert!(!fixture.gives(name), "{name}");
        }
    }

    #[test]
    fn only_eq_hash_and_structural_traits_are_unseen_when_added() {
        let fixture = InferableFixture::new();
        for name in ["eq", "hash", "show"] {
            assert!(fixture.adds_unseen(name), "{name}");
        }
        for name in ["clone", "copy", "partial-eq"] {
            assert!(!fixture.adds_unseen(name), "{name}");
        }
    }
}
