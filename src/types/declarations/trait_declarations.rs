use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::traits::RustTraitPaths;
use crate::types::traits::StructuralTrait;
use crate::types::traits::TraitMethods;
use crate::types::traits::TraitTable;
use crate::types::ty::{GenericParam, Scheme};
use crate::types::typed_trait::TypedTrait;
use crate::types::typed_trait_impl::TypedTraitImpl;

#[derive(Default)]
pub struct TraitDeclarations {
    pub(in crate::types) table: TraitTable,
    pub(in crate::types) definitions: Vec<TypedTrait>,
    pub(in crate::types) impls: Vec<TypedTraitImpl>,
    pub(in crate::types) methods: TraitMethods,
    pub(in crate::types) impl_methods: FxHashMap<BindingId, usize>,
    pub(in crate::types) rust_paths: RustTraitPaths,
    pub(in crate::types) structural: Vec<StructuralTrait>,
}

impl TraitDeclarations {
    pub(in crate::types) fn record_impl_params(
        &mut self,
        position: usize,
        params: Vec<GenericParam>,
    ) {
        let implementation = &mut self.impls[position];
        implementation.params = params.clone();
        let implementor = implementation.implementor.clone();
        if let Some(rows) = self.table.reached_rows_mut(implementation.trait_binding) {
            let scheme = Scheme {
                lifetimes: Vec::new(),
                params,
                body: implementor.clone(),
            };
            rows.set_scheme(&implementor, scheme);
        }
    }

    pub fn table(&self) -> &TraitTable {
        &self.table
    }

    pub fn definitions(&self) -> &[TypedTrait] {
        &self.definitions
    }

    pub fn impls(&self) -> &[TypedTraitImpl] {
        &self.impls
    }

    pub fn methods(&self) -> &TraitMethods {
        &self.methods
    }

    pub fn rust_paths(&self) -> &RustTraitPaths {
        &self.rust_paths
    }

    pub fn structural(&self) -> &[StructuralTrait] {
        &self.structural
    }
}

#[cfg(test)]
mod tests {
    use crate::types::declarations::DeclarationsFixture;
    use crate::types::ty::Bound;
    use crate::types::{GenericAnswer, Type};

    const SOURCE: &str = "
        (use kernel trait)
        (trait shown (show (fn ((ref self)) int)))
        (impl shown (vec a) (show (items) (len items)))
        (defn main () (do))";

    struct ImplParamsFixture {
        declarations: DeclarationsFixture,
    }

    impl ImplParamsFixture {
        fn new() -> Self {
            Self {
                declarations: DeclarationsFixture::new(SOURCE),
            }
        }

        fn shown_position(&self) -> usize {
            let shown = self.declarations.trait_named("shown");
            self.declarations
                .traits()
                .impls()
                .iter()
                .position(|implementation| implementation.trait_binding == shown)
                .expect("the source implements shown")
        }

        fn require_clone(&mut self) {
            let position = self.shown_position();
            let mut params = self.declarations.traits().impls()[position].params.clone();
            let clone = self.declarations.trait_named("clone");
            params[0].bounds.push(Bound::plain(clone));
            self.declarations.record_impl_params(position, params);
        }

        fn shows_errors(&self) -> bool {
            let errors = Type::Named(
                self.declarations.rust_type_named("vec"),
                vec![Type::Named(
                    self.declarations.rust_type_named("io-error"),
                    Vec::new(),
                )],
            );
            let shown = Bound::plain(self.declarations.trait_named("shown"));
            self.declarations
                .traits()
                .table()
                .satisfies(&shown, &errors, &GenericAnswer::never())
        }
    }

    #[test]
    fn recorded_params_replace_the_impl_params() {
        let mut fixture = ImplParamsFixture::new();
        fixture.require_clone();
        let position = fixture.shown_position();
        let params = &fixture.declarations.traits().impls()[position].params;
        assert_eq!(params[0].bounds.len(), 1);
    }

    #[test]
    fn recorded_params_bound_the_implementor_in_the_trait_table() {
        let mut fixture = ImplParamsFixture::new();
        assert!(fixture.shows_errors());
        fixture.require_clone();
        assert!(!fixture.shows_errors());
    }
}
