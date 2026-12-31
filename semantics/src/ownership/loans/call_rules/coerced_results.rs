use std::ptr;

use rustc_hash::FxHashMap;

use super::borrowed_views::BorrowedViews;
use super::coerced_arguments::CoercedArgument;
use crate::ownership::loan_slots::FieldReads;
use crate::ownership::loans::scopes::value_results::ValueResults;
use crate::types::{Type, TypedBinder, TypedControl, TypedExpr, TypedExprKind};

pub struct CoercedResults<'r> {
    kept: FxHashMap<*const TypedExpr, usize>,
    views: BorrowedViews<'r>,
}

impl<'r> CoercedResults<'r> {
    pub fn new(fields: &'r FieldReads<'r>) -> Self {
        Self {
            kept: FxHashMap::default(),
            views: BorrowedViews::new(fields),
        }
    }

    pub fn add_name(&mut self, name: &TypedBinder, value: &TypedExpr) {
        self.views.add_name(name, value);
    }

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
            self.views.add_halves_of(matched);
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

    pub fn layers_dropped_from(&self, value: &TypedExpr) -> usize {
        (self.kept.get(&ptr::from_ref(value))).map_or(0, |kept| self.beyond(value, *kept))
    }

    fn beyond(&self, value: &TypedExpr, kept: usize) -> usize {
        let layers = value.ty.depth_of_references_and_muts();
        (layers + usize::from(self.views.are_borrowed_by(value))).saturating_sub(kept)
    }
}
