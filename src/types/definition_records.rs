use super::ty::Type;
use super::type_text::TypeTextOperand;
use super::typed::{ClosureType, TypedExpr, TypedExprKind};
use crate::core::BindingId;
use crate::source::Span;

#[derive(Default)]
pub(super) struct DefinitionRecords {
    closures: Vec<Type>,
    type_text_operands: Vec<TypeTextOperand>,
}

impl DefinitionRecords {
    pub(super) fn note_closure(&mut self, expr: &TypedExpr) {
        if let TypedExprKind::Fn(_) = expr.kind {
            self.closures.push(expr.ty.clone());
        }
    }

    pub(super) fn forget_closures(&mut self) {
        self.closures.clear();
    }

    pub(super) fn keep_operand(&mut self, form: Span, operand: &TypedExpr) {
        self.type_text_operands.push(TypeTextOperand {
            form,
            value: operand.clone(),
        });
    }

    pub(super) fn take_closure_types(&mut self, definition: BindingId) -> Vec<ClosureType> {
        let closures = self.closures.drain(..);
        closures.map(|ty| ClosureType { definition, ty }).collect()
    }

    pub(super) fn take_operands(&mut self) -> Vec<TypeTextOperand> {
        std::mem::take(&mut self.type_text_operands)
    }
}
