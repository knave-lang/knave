use super::lent_to_result::LentToResult;
use crate::core::BindingId;
use crate::ownership::bound_locals::BoundLocal;
use crate::ownership::dropped_value::DroppedValue;
use crate::ownership::loan_slots::CoercedReferences;
use crate::types::{TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedProgram};

pub struct DroppedNames<'p> {
    function: &'p TypedLambda,
    program: &'p TypedProgram,
}

impl<'p> DroppedNames<'p> {
    pub fn of(function: &'p TypedLambda, program: &'p TypedProgram) -> Self {
        Self { function, program }
    }

    pub fn lent_by(
        &self,
        (borrow, lent): (&TypedExpr, &TypedExpr),
        bound: Option<BoundLocal>,
    ) -> Option<LentToResult> {
        let TypedExprKind::Leaf(TypedLeaf::Local(name)) = lent.kind else {
            return None;
        };
        let dropped = if lent.ty.is_reference() {
            self.held_reference(name, bound)
        } else {
            self.loop_value(name, bound)
        }?;
        Self::adds_a_reference(borrow, lent).then(|| LentToResult::new(borrow, dropped))
    }

    fn held_reference(&self, name: BindingId, bound: Option<BoundLocal>) -> Option<DroppedValue> {
        let is_in_the_function = bound.is_some() || self.is_a_parameter(name);
        let span = self.program.bindings.get(name).span()?;
        is_in_the_function.then_some(DroppedValue::HeldReference(span))
    }

    fn is_a_parameter(&self, name: BindingId) -> bool {
        (self.function.params.iter()).any(|parameter| parameter.binding == name)
    }

    fn loop_value(&self, name: BindingId, bound: Option<BoundLocal>) -> Option<DroppedValue> {
        let span = self.program.bindings.get(name).span()?;
        matches!(bound, Some(BoundLocal::LoopBinder(_))).then_some(DroppedValue::BlockLocal(span))
    }

    fn adds_a_reference(borrow: &TypedExpr, lent: &TypedExpr) -> bool {
        CoercedReferences::between(&borrow.ty, &lent.ty) != CoercedReferences::NONE
    }
}
