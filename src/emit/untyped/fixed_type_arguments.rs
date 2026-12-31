use rustc_hash::FxHashSet;

use crate::source::Span;
use crate::types::{GenericId, TypedExpr};

#[derive(Default)]
pub(in crate::emit) struct FixedTypeArguments {
    arguments: FxHashSet<(Span, GenericId)>,
}

impl FixedTypeArguments {
    pub(in crate::emit) fn new(arguments: FxHashSet<(Span, GenericId)>) -> Self {
        Self { arguments }
    }

    pub(super) fn include(&self, function: &TypedExpr, parameter: GenericId) -> bool {
        self.arguments.contains(&(function.span, parameter))
    }
}
