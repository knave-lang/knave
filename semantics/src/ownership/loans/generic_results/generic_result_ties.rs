use std::rc::Rc;

use super::readable_parts::ReadableParts;
use super::variable_ties::VariableTies;
use crate::ownership::call_ties::CallTies;
use crate::ownership::kept_by_result::KeptByResult;
use crate::ownership::loans::BorrowHoldingTypes;
use crate::ownership::result_ties::ResultTies;
use crate::types::{PassedCall, TemplateTies, Type, TypedExpr};

pub struct GenericResultTies<'p> {
    shown: Rc<ResultTies<'p>>,
    borrow_holding: BorrowHoldingTypes<'p>,
}

impl<'p> GenericResultTies<'p> {
    pub fn beside(shown: Rc<ResultTies<'p>>) -> Self {
        let borrow_holding = BorrowHoldingTypes::new(shown.program());
        Self {
            shown,
            borrow_holding,
        }
    }

    fn through_variables(&self, callee: &TypedExpr) -> Option<TemplateTies> {
        let result = callee.ty.function_result()?;
        if !Self::gives_a_closure(result) || self.has_several_readable_parts(result) {
            return None;
        }
        let declared = self.shown.declared_type(callee)?;
        let instantiations = &self.shown.program().ownership.single_instantiations;
        let declared = instantiations.instantiated(declared);
        if instantiations.leave_undecided(&declared) {
            return None;
        }
        VariableTies::of(&self.borrow_holding, &declared, &callee.ty)
    }

    fn gives_a_closure(result: &Type) -> bool {
        let is_a_closure = |ty: &Type| matches!(ty, Type::Function(..));
        match result {
            Type::Named(_, parts) => parts.iter().any(is_a_closure),
            _ => is_a_closure(result),
        }
    }

    fn has_several_readable_parts(&self, result: &Type) -> bool {
        ReadableParts::new(self.shown.program(), &self.borrow_holding).are_several_in(result)
    }
}

impl CallTies for GenericResultTies<'_> {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies> {
        let shown = self.shown.of(call)?;
        Some(match self.through_variables(call.callee) {
            Some(through_variables) => shown | through_variables,
            None => shown,
        })
    }

    fn leave_out(&self, callee: &TypedExpr, position: usize) -> bool {
        self.shown.leave_out(callee, position)
    }

    fn references_declared(&self, callee: &TypedExpr, position: usize) -> usize {
        self.shown.references_declared(callee, position)
    }

    fn lends_a_written_mut_at_the_call(&self, callee: &TypedExpr, position: usize) -> bool {
        (self.shown).lends_a_written_mut_at_the_call(callee, position)
    }

    fn emitted_order(&self, call: PassedCall<'_>) -> Vec<usize> {
        self.shown.emitted_order(call)
    }

    fn kept_by_the_result_of(&self, callee: &TypedExpr) -> KeptByResult {
        self.shown.kept_by_the_result_of(callee)
    }
}
