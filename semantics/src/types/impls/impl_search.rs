use super::impl_position::ImplPosition;
use crate::core::BindingId;
use crate::types::declarations::TraitDeclarations;
use crate::types::obligations::{Implementor, ImplementorMatch, PatternMatch};
use crate::types::ty::{Scheme, Type};
use crate::types::typed_trait_impl::TypedTraitImpl;

pub(in crate::types) struct FoundImpl {
    pub(in crate::types) position: ImplPosition,
    pub(in crate::types) arguments: Vec<Type>,
}

pub(in crate::types) struct ImplSearch<'t> {
    traits: &'t TraitDeclarations,
}

impl<'t> ImplSearch<'t> {
    pub(in crate::types) fn new(traits: &'t TraitDeclarations) -> Self {
        Self { traits }
    }

    pub(in crate::types) fn find(
        &self,
        trait_binding: BindingId,
        implementor: &Type,
    ) -> Option<FoundImpl> {
        let inclusions = self.traits.table().inclusions();
        ImplPosition::all(self.traits.impls().len()).find_map(|position| {
            let implementation = position.among(self.traits.impls());
            if !inclusions.is_met_by(trait_binding, implementation.trait_binding) {
                return None;
            }
            let arguments = Self::arguments(implementation, implementor)?;
            Some(FoundImpl {
                position,
                arguments,
            })
        })
    }

    pub(in crate::types) fn is_in_a_row(
        &self,
        trait_binding: BindingId,
        implementor: &Type,
    ) -> bool {
        let rows = self.traits.table().rows(trait_binding);
        rows.candidate_rows(implementor).any(|row| {
            let fit = ImplementorMatch::match_pattern(row, &row.scheme.body, implementor);
            matches!(fit, PatternMatch::Matched(_))
        })
    }

    fn arguments(implementation: &TypedTraitImpl, implementor: &Type) -> Option<Vec<Type>> {
        if !implementation.implementor.shares_head_with(implementor) {
            return None;
        }
        let row = Implementor {
            scheme: Scheme {
                lifetimes: Vec::new(),
                params: implementation.params.clone(),
                body: implementation.implementor.clone(),
            },
            argument: None,
        };
        let fit = ImplementorMatch::match_pattern(&row, &row.scheme.body, implementor);
        let PatternMatch::Matched(mut bound) = fit else {
            return None;
        };
        let params = implementation.params.iter();
        Some(params.map_while(|param| bound.remove(&param.id)).collect())
    }
}
