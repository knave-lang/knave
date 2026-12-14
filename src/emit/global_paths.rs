use super::fragment::{Code, Precedence};
use super::plan::{EmitPlan, ItemKind};
use crate::core::{BindingId, ModuleId};
use crate::types::{Borrow, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct GlobalPaths<'a> {
    plan: &'a EmitPlan<'a>,
    module: ModuleId,
}

impl<'a> GlobalPaths<'a> {
    pub(super) fn new(plan: &'a EmitPlan<'a>, module: ModuleId) -> Self {
        Self { plan, module }
    }

    pub(super) fn value(&self, binding: BindingId) -> Code {
        let path = self.path(binding);
        if self.is_static(binding) {
            Code::with(format!("*{path}"), Precedence::Prefix)
        } else {
            Code::atom(path)
        }
    }

    pub(super) fn static_place(&self, binding: BindingId) -> Option<Code> {
        self.is_static(binding)
            .then(|| Code::atom(self.path(binding)))
    }

    pub(super) fn coerced_argument(
        &self,
        callee: &TypedExpr,
        position: usize,
        argument: &TypedArgument,
    ) -> Option<Code> {
        let TypedExprKind::Leaf(TypedLeaf::Global(binding)) = &argument.value.kind else {
            return None;
        };
        let place = self.static_place(*binding)?;
        let coerces =
            argument.borrow == Borrow::Shared && self.takes_concrete_parameter(callee, position);
        coerces.then(|| {
            Code::joined(vec![Code::atom("&"), place], Precedence::Prefix)
                .spanned(argument.value.span)
        })
    }

    fn path(&self, binding: BindingId) -> String {
        self.plan.path_to(binding, self.module)
    }

    fn is_static(&self, binding: BindingId) -> bool {
        self.plan.item(binding).map(|item| item.kind) == Some(ItemKind::Static)
    }

    fn takes_concrete_parameter(&self, callee: &TypedExpr, position: usize) -> bool {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function)) => {
                self.declares_concrete_parameter(*function, position)
            }
            _ => true,
        }
    }

    fn declares_concrete_parameter(&self, function: BindingId, position: usize) -> bool {
        self.plan
            .definition(function)
            .and_then(|definition| definition.scheme.body.parameters()?.get(position))
            .is_some_and(|parameter| parameter.is_concrete())
    }
}
