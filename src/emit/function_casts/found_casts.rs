use rustc_hash::{FxHashMap, FxHashSet};

use crate::emit::shared_functions::ExpressionAddress;
use crate::source::Span;
use crate::types::TypedExpr;

#[derive(Default)]
pub(super) struct FoundCasts {
    read: FxHashMap<ExpressionAddress, CastState>,
    cast_spans: FxHashSet<Span>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CastState {
    Cast,
    Uncast,
}

impl FoundCasts {
    pub(super) fn add(&mut self, function: &TypedExpr) {
        self.read
            .insert(ExpressionAddress::of(function), CastState::Cast);
        self.cast_spans.insert(function.span);
    }

    pub(super) fn leave(&mut self, function: &TypedExpr) {
        self.read
            .insert(ExpressionAddress::of(function), CastState::Uncast);
    }

    pub(super) fn contain(&self, function: &TypedExpr) -> bool {
        match self.read.get(&ExpressionAddress::of(function)) {
            Some(state) => *state == CastState::Cast,
            None => self.contain_the_original_of(function),
        }
    }

    fn contain_the_original_of(&self, copy: &TypedExpr) -> bool {
        self.cast_spans.contains(&copy.span)
    }
}
