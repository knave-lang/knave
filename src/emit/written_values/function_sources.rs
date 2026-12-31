use super::function_source::FunctionSource;
use crate::core::BindingId;
use crate::emit::item_kind::ItemKind;
use crate::emit::plan::EmitPlan;
use crate::ownership::{LambdaAddress, Subtree};
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Clone, Copy)]
pub(in crate::emit) struct FunctionSources<'a> {
    plan: &'a EmitPlan<'a>,
}

impl<'a> FunctionSources<'a> {
    pub(in crate::emit) fn new(plan: &'a EmitPlan<'a>) -> Self {
        Self { plan }
    }

    pub(in crate::emit) fn written_at(&self, value: &TypedExpr) -> Option<FunctionSource> {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function, _)) => self
                .is_emitted_function(*function)
                .then_some(FunctionSource::Named(*function)),
            TypedExprKind::Fn(lambda) => (Subtree::first_capture(value).is_none())
                .then(|| FunctionSource::Closure(LambdaAddress::of(lambda))),
            _ => None,
        }
    }

    fn is_emitted_function(&self, binding: BindingId) -> bool {
        (self.plan.item(binding)).is_some_and(|item| item.kind == ItemKind::Function)
    }
}
