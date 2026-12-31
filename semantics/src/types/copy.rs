mod changed_value_bounds;
mod copying_use;
mod inferred_copies;
mod needed_copies;

use rustc_hash::FxHashMap;

use super::declarations::Declarations;
use super::path_trait_rules::PathTraitRules;
use super::size::TypeSizes;
use super::traits::TraitTable;
use super::ty::{GenericId, GenericParam, Type};
use crate::core::{BindingArena, BindingId, CopyTrait};

pub(in crate::types) use changed_value_bounds::ChangedValueBounds;
pub use copying_use::CopyingUse;
pub use inferred_copies::InferredCopies;
pub use needed_copies::NeededCopies;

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

    use super::CopyRules;
    use crate::core::{BindingArena, BindingInfo, BindingKind, ModuleId, PrimitiveType};
    use crate::types::Type;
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
    fn a_compile_time_type_is_copy_though_no_trait_lists_it() {
        let fixture = CopyTraitFixture::new();
        for compile_time in [
            Type::Primitive(PrimitiveType::Form),
            Type::Primitive(PrimitiveType::Never),
        ] {
            let rules = fixture.rules();
            assert!(rules.is_copy(&compile_time));
            let mut some_instance = [compile_time, Type::bool()]
                .into_iter()
                .map(|value| (rules.path_rules()).hold_for_some_instance_when(&value, |_| None));
            assert_eq!(some_instance.next(), Some(true));
            assert_eq!(some_instance.next(), Some(false));
        }
    }
}
