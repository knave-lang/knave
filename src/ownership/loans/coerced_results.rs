use std::ptr;

use rustc_hash::FxHashMap;

use super::value_results::ValueResults;
use crate::types::{Borrow, PassedCall, Type, TypedExpr, TypedExprKind};

#[derive(Clone, Copy)]
pub struct CoercedValue<'e> {
    pub value: &'e TypedExpr,
    pub layers: usize,
}

#[derive(Default)]
pub struct CoercedResults {
    kept: FxHashMap<*const TypedExpr, usize>,
}

impl CoercedResults {
    pub fn add(&mut self, coerced: CoercedValue<'_>) {
        let results = ValueResults::of(coerced.value);
        if results.is_empty() {
            (self.kept).insert(ptr::from_ref(coerced.value), coerced.layers);
        }
        for value in results {
            self.add(CoercedValue { value, ..coerced });
        }
    }

    pub fn layers_dropped_from(&self, value: &TypedExpr) -> usize {
        (self.kept.get(&ptr::from_ref(value))).map_or(0, |kept| Self::beyond(value, *kept))
    }

    fn beyond(value: &TypedExpr, kept: usize) -> usize {
        let layers = value.ty.depth_of_references_and_muts();
        (layers + usize::from(Self::borrows_a_stored_view(value))).saturating_sub(kept)
    }

    fn borrows_a_stored_view(value: &TypedExpr) -> bool {
        matches!(&value.ty, Type::Ref(_, viewed) if viewed.is_held_as_view())
            && match &value.kind {
                TypedExprKind::Borrow(_, lent) => lent.ty.is_held_as_view(),
                _ => Self::reaches_into_a_lent_store(value),
            }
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
        (ty.parts().into_iter()).any(|part| part.is_held_as_view() || Self::stores_a_view(part))
    }
}
