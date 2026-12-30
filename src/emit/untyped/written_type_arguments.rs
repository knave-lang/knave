use rustc_hash::FxHashSet;

use crate::source::Span;
use crate::types::{GenericId, TypedExpr};

#[derive(Default)]
pub(in crate::emit) struct WrittenTypeArguments {
    arguments: FxHashSet<(Span, GenericId)>,
}

impl WrittenTypeArguments {
    pub(in crate::emit) fn new(arguments: FxHashSet<(Span, GenericId)>) -> Self {
        Self { arguments }
    }

    pub(super) fn fix(&self, function: &TypedExpr, parameter: GenericId) -> bool {
        self.arguments.contains(&(function.span, parameter))
    }
}
