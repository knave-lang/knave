use std::borrow::Cow;

use crate::emit::plan::EmitPlan;
use crate::ownership::InlineSignature;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub(super) struct DeclaredCallee<'a> {
    signature: Cow<'a, Type>,
}

impl<'a> DeclaredCallee<'a> {
    pub(super) fn of(
        program: &'a TypedProgram,
        plan: &'a EmitPlan<'a>,
        callee: &TypedExpr,
    ) -> Option<Self> {
        let signature = match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function, _)) => {
                Cow::Borrowed(&plan.definition(*function)?.scheme.body)
            }
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                InlineSignature::of(&program.template_borrows, template, &callee.ty)?
            }
            _ => return None,
        };
        Some(Self { signature })
    }

    pub(super) fn signature(&self) -> &Type {
        &self.signature
    }

    pub(super) fn only_calls(&self, position: usize) -> bool {
        let Type::Function(_, parameters, result) = self.signature() else {
            return false;
        };
        matches!(parameters.get(position), Some(Type::Function(..))) && !result.holds_function()
    }
}
