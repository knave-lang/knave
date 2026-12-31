use crate::core::BindingId;
use crate::source::Span;
use crate::types::ty::Type;
use crate::types::typed::{ClosureType, TypeTextOperand, TypedExpr, TypedExprKind};

#[derive(Default)]
pub(in crate::types) struct DefinitionRecords {
    closures: Vec<Type>,
    type_text_operands: Vec<TypeTextOperand>,
}

impl DefinitionRecords {
    pub(in crate::types) fn note_closure(&mut self, expr: &TypedExpr) {
        if let TypedExprKind::Fn(_) = expr.kind {
            self.closures.push(expr.ty.clone());
        }
    }

    pub(in crate::types) fn forget_closures(&mut self) {
        self.closures.clear();
    }

    pub(in crate::types) fn keep_operand(&mut self, form: Span, operand: &TypedExpr) {
        self.type_text_operands.push(TypeTextOperand {
            form,
            value: operand.clone(),
        });
    }

    pub(in crate::types) fn take_closure_types(
        &mut self,
        definition: BindingId,
    ) -> Vec<ClosureType> {
        let closures = self.closures.drain(..);
        closures.map(|ty| ClosureType { definition, ty }).collect()
    }

    pub(in crate::types) fn take_operands(&mut self) -> Vec<TypeTextOperand> {
        std::mem::take(&mut self.type_text_operands)
    }
}
