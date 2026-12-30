use std::ptr;

use rustc_hash::{FxHashMap, FxHashSet};

use super::coerced_arguments::CoercedArgument;
use crate::core::BindingId;
use crate::ownership::loans::scopes::value_results::ValueResults;
use crate::types::{
    Borrow, PassedCall, Type, TypedControl, TypedExpr, TypedExprKind, TypedLeaf, TypedMatch,
    TypedPatternKind,
};

#[derive(Default)]
pub struct CoercedResults {
    kept: FxHashMap<*const TypedExpr, usize>,
    halves_of_borrowed_values: FxHashSet<BindingId>,
}

impl CoercedResults {
    pub fn add(&mut self, coerced: &CoercedArgument<'_>) {
        self.keep(coerced.layers, coerced.value);
    }

    pub fn add_results_of(&mut self, value: &TypedExpr) {
        let layers = Self::layers_of(&value.ty);
        for result in ValueResults::of(value) {
            if Self::layers_of(&result.ty) > layers {
                self.keep(layers, result);
            }
        }
    }

    fn layers_of(ty: &Type) -> usize {
        ty.depth_of_references_and_muts() + usize::from(ty.is_held_as_view())
    }

    fn keep(&mut self, layers: usize, value: &TypedExpr) {
        if let TypedExprKind::Control(TypedControl::Match(matched)) = &value.kind {
            self.note_borrowed_halves(matched);
        }
        let results = ValueResults::of(value);
        if results.is_empty() {
            (self.kept.entry(ptr::from_ref(value)))
                .and_modify(|kept| *kept = layers.min(*kept))
                .or_insert(layers);
        }
        for result in results {
            self.keep(layers, result);
        }
    }

    fn note_borrowed_halves(&mut self, matched: &TypedMatch) {
        if matched.value.ty.is_reference() {
            let binders = (matched.arms.iter())
                .filter(|arm| !matches!(arm.pattern.kind, TypedPatternKind::Bind(_)))
                .flat_map(|arm| arm.pattern.binders());
            (self.halves_of_borrowed_values).extend(binders.map(|binder| binder.binding));
        }
    }

    pub fn layers_dropped_from(&self, value: &TypedExpr) -> usize {
        (self.kept.get(&ptr::from_ref(value))).map_or(0, |kept| self.beyond(value, *kept))
    }

    fn beyond(&self, value: &TypedExpr, kept: usize) -> usize {
        let layers = value.ty.depth_of_references_and_muts();
        (layers + usize::from(self.borrows_a_stored_view(value))).saturating_sub(kept)
    }

    fn borrows_a_stored_view(&self, value: &TypedExpr) -> bool {
        matches!(&value.ty, Type::Ref(_, viewed) if viewed.is_held_as_view())
            && (self.is_half_of_a_borrowed_value(value) || Self::reaches_into_a_lent_store(value))
    }

    fn is_half_of_a_borrowed_value(&self, value: &TypedExpr) -> bool {
        matches!(&value.kind, TypedExprKind::Leaf(TypedLeaf::Local(binding))
            if self.halves_of_borrowed_values.contains(binding))
    }

    fn reaches_into_a_lent_store(value: &TypedExpr) -> bool {
        PassedCall::of(value).is_some_and(|call| {
            (call.arguments.iter()).any(|argument| {
                let passed = &argument.value;
                if argument.borrow == Borrow::Shared || passed.ty.is_reference() {
                    Self::stores_a_view(passed.ty.innermost_referent())
                } else {
                    Self::reaches_into_a_lent_store(passed)
                }
            })
        })
    }

    fn stores_a_view(ty: &Type) -> bool {
        (ty.parts().into_iter()).any(|part| part.is_held_as_view())
    }
}
