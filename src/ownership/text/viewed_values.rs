use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::source::Span;
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf};

pub struct ViewedValues<'v> {
    parameters: &'v FxHashSet<BindingId>,
    results: FxHashSet<Span>,
}

impl<'v> ViewedValues<'v> {
    pub fn new(parameters: &'v FxHashSet<BindingId>) -> Self {
        Self {
            parameters,
            results: FxHashSet::default(),
        }
    }

    pub fn add_result(&mut self, call: &TypedExpr) {
        self.results.insert(call.span);
    }

    pub fn reads(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.parameters.contains(binding),
            TypedExprKind::Call(..) => self.results.contains(&value.span),
            TypedExprKind::Control(control) => {
                control.tails().into_iter().any(|tail| self.reads(tail))
            }
            _ => false,
        }
    }
}
