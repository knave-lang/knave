pub(super) mod copying_use;

use rustc_hash::FxHashMap;

use self::copying_use::CopyingUse;
use super::declarations::Declarations;
use super::path_trait_rules::PathTraitRules;
use super::size::TypeSizes;
use super::traits::TraitTable;
use super::ty::{GenericId, GenericParam, Type};
use crate::core::{BindingArena, BindingId, CopyTrait};
use crate::source::Span;

#[derive(Clone, Debug, Default)]
pub struct InferredCopies {
    parameters: FxHashMap<BindingId, CopyingUse>,
}

impl InferredCopies {
    fn insert(&mut self, binding: BindingId, copying: CopyingUse) {
        self.parameters.entry(binding).or_insert(copying);
    }

    pub fn copy_again(&mut self, binding: BindingId, copied_again: Span) {
        self.insert(binding, CopyingUse::Again(copied_again));
    }

    pub fn copy_beside_change(&mut self, binding: BindingId, copied: Span) {
        self.insert(binding, CopyingUse::BesideChange(copied));
    }

    pub fn change_in_loop(&mut self, binding: BindingId, changed: Span) {
        self.insert(binding, CopyingUse::ChangeInLoop(changed));
    }

    pub fn extend(&mut self, other: InferredCopies) {
        for (binding, copying) in other.parameters {
            self.insert(binding, copying);
        }
    }

    pub fn copying_use(&self, binding: BindingId) -> Option<CopyingUse> {
        self.parameters.get(&binding).copied()
    }

    pub fn parameters(&self) -> impl Iterator<Item = BindingId> {
        self.parameters.keys().copied()
    }

    pub fn is_empty(&self) -> bool {
        self.parameters.is_empty()
    }
}

pub struct CopyRules<'a> {
    traits: &'a TraitTable,
    sizes: TypeSizes<'a>,
    copy: PathTraitRules<'a>,
}

impl<'a> CopyRules<'a> {
    pub fn new(
        declarations: &'a Declarations,
        generics: &'a FxHashMap<GenericId, GenericParam>,
    ) -> Self {
        Self {
            traits: declarations.traits().table(),
            sizes: TypeSizes::new(declarations.types().structs(), declarations.types().enums()),
            copy: PathTraitRules::new(declarations, generics, CopyTrait::PATH),
        }
    }

    pub fn copy_trait_name<'b>(&self, bindings: &'b BindingArena) -> &'b str {
        bindings.get(self.copy_trait()).name()
    }

    pub fn copy_trait(&self) -> BindingId {
        self.copy
            .first_trait()
            .expect("the prelude defines a copy trait")
    }

    pub fn is_copy(&self, value: &Type) -> bool {
        self.copy.hold_for(value)
    }

    pub fn path_rules(&self) -> &PathTraitRules<'a> {
        &self.copy
    }

    pub fn is_small_copy(&self, value: &Type) -> bool {
        self.is_copy(value) && self.sizes.is_small(value)
    }

    pub fn bound_allows_only_copy_values(&self, bound: BindingId) -> bool {
        self.bound_allows_only_copy(bound)
            && self.traits.get(bound).is_some_and(|rust_trait| {
                rust_trait
                    .rows()
                    .reached()
                    .implementors()
                    .iter()
                    .all(|implementor| !implementor.scheme.body.is_reference())
            })
    }

    fn bound_allows_only_copy(&self, bound: BindingId) -> bool {
        self.traits.get(bound).is_some_and(|rust_trait| {
            let implementors = rust_trait.rows().reached().implementors();
            !implementors.is_empty()
                && implementors.iter().all(|implementor| {
                    implementor.scheme.params.is_empty() && self.is_copy(&implementor.scheme.body)
                })
        })
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashMap;

    use super::{CopyRules, InferredCopies};
    use crate::core::{BindingArena, BindingId, BindingInfo, BindingKind, ModuleId, PrimitiveType};
    use crate::source::{SourceId, Span};
    use crate::types::Type;
    use crate::types::copy::copying_use::CopyingUse;
    use crate::types::obligations::Implementor;
    use crate::types::traits::LoweredRows;
    use crate::types::traits::RustTrait;
    use crate::types::traits::TraitTable;
    use crate::types::ty::Scheme;

    struct CopyTraitFixture {
        declarations: crate::types::Declarations,
        generics: FxHashMap<crate::types::GenericId, crate::types::GenericParam>,
        bound: crate::core::BindingId,
    }

    impl CopyTraitFixture {
        fn new() -> Self {
            let mut bindings = BindingArena::default();
            let bound = bindings.add(BindingInfo::new(
                "copy".into(),
                BindingKind::Trait(ModuleId::new(0)),
                None,
            ));
            let mut traits = TraitTable::default();
            traits.add(
                bound,
                RustTrait::written(
                    "Copy".into(),
                    None,
                    LoweredRows::new(
                        vec![Implementor {
                            scheme: Scheme::monomorphic(Type::Primitive(PrimitiveType::I64)),
                            argument: None,
                        }],
                        Vec::new(),
                    ),
                ),
            );
            Self {
                declarations: crate::types::Declarations::with_traits(traits),
                generics: FxHashMap::default(),
                bound,
            }
        }

        fn rules(&self) -> CopyRules<'_> {
            CopyRules::new(&self.declarations, &self.generics)
        }
    }

    #[test]
    fn a_trait_whose_implementors_are_copy_allows_only_copy_values() {
        let fixture = CopyTraitFixture::new();
        assert!(fixture.rules().bound_allows_only_copy_values(fixture.bound));
    }

    #[test]
    fn a_parameter_keeps_the_first_use_that_copies_it_again() {
        let parameter = BindingId::from_index(0);
        let second_use = CopyingUse::Again(Span::new(SourceId::new(0), 10..11));
        let third_use = CopyingUse::Again(Span::new(SourceId::new(0), 12..13));
        let mut copies = InferredCopies::default();
        copies.insert(parameter, second_use);
        copies.insert(parameter, third_use);
        assert_eq!(copies.copying_use(parameter), Some(second_use));
    }
}
