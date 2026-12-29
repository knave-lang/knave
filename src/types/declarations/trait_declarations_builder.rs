use rustc_hash::FxHashSet;

use super::collected_impl::CollectedImpl;
use super::collected_rust_trait::CollectedRustTrait;
use super::collected_trait::CollectedTrait;
use super::trait_declarations::TraitDeclarations;
use crate::core::{BindingArena, BindingId, BindingInfo};
use crate::types::fields::FieldTrait;
use crate::types::selfless_methods::SelflessMethods;
use crate::types::traits::StructuralTrait;

pub(in crate::types) struct TraitDeclarationsBuilder<'a> {
    traits: &'a mut TraitDeclarations,
}

impl<'a> TraitDeclarationsBuilder<'a> {
    pub(in crate::types) fn new(traits: &'a mut TraitDeclarations) -> Self {
        Self { traits }
    }

    pub(in crate::types) fn enter_trait(
        self,
        collected: CollectedTrait,
        selfless_methods: &mut SelflessMethods,
        synthetic: &mut FxHashSet<BindingId>,
    ) {
        let traits = self.traits;
        traits
            .table
            .add(collected.definition.binding, collected.rust_trait);
        for (method, selfless) in collected.selfless {
            selfless_methods.insert(method, selfless);
        }
        for method in &collected.definition.methods {
            synthetic.extend(std::iter::once(method.binding).chain(method.default));
            let info = collected.definition.method_info(method);
            traits.methods.record_method(method.binding, info);
            if let Some(default) = method.default {
                traits
                    .methods
                    .record_default(default, collected.definition.binding);
            }
        }
        traits.definitions.push(collected.definition);
    }

    pub(in crate::types) fn enter_field_traits(
        self,
        field_traits: Vec<FieldTrait>,
        bindings: &mut BindingArena,
    ) {
        let infos: Vec<BindingInfo> = (field_traits.iter())
            .map(|field_trait| field_trait.binding_info(bindings))
            .collect();
        bindings.extend(infos);
        let newest_first = bindings.ids().rev();
        for (binding, field_trait) in newest_first.zip(field_traits.into_iter().rev()) {
            let shared = field_trait.shared_as(binding);
            let (field, rust_trait) = field_trait.into_rust_trait();
            self.traits.table.add(binding, rust_trait);
            let field_traits = &mut self.traits.rust_paths.field_traits;
            field_traits.bindings_mut().record(field, shared);
        }
    }

    pub(in crate::types) fn enter_rust_trait(
        self,
        collected: CollectedRustTrait,
        synthetic: &mut FxHashSet<BindingId>,
    ) {
        let traits = self.traits;
        traits
            .table
            .add(collected.declaration.binding, collected.rust_trait);
        if let Some(included) = collected.declaration.relations.included {
            traits
                .table
                .include(collected.declaration.binding, included);
        }
        traits.rust_paths.record(collected.declaration);
        for (method, info) in collected.methods {
            synthetic.insert(method);
            traits.methods.record_method(method, info);
        }
    }

    pub(in crate::types) fn enter_impl(
        self,
        collected: CollectedImpl,
        synthetic: &mut FxHashSet<BindingId>,
    ) {
        let traits = self.traits;
        if let Some(rows) = traits
            .table
            .reached_rows_mut(collected.definition.trait_binding)
        {
            rows.add(collected.implementor);
        }
        let position = traits.impls.len();
        for method in &collected.definition.methods {
            synthetic.insert(method.binding);
            traits.impl_methods.insert(method.binding, position);
        }
        traits.impls.push(collected.definition);
    }

    pub(in crate::types) fn add_structural(self, structural: StructuralTrait) {
        self.traits.structural.push(structural);
    }
}
