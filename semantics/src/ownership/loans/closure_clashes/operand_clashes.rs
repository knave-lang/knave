use super::lent_places::LentPlaces;
use super::searched_function::SearchedFunction;
use crate::diagnostic::Diagnostic;
use crate::ownership::dropped_value::DroppedValue;
use crate::ownership::loans::lending::Lending;
use crate::ownership::loans::loan_conflict::LoanConflict;
use crate::ownership::loans::loan_holder::LoanHolder;
use crate::ownership::problems::OwnershipProblems;
use crate::types::{PassedCall, TypedBlock, TypedControl, TypedExpr, TypedExprKind};

pub struct OperandClashes<'s, 'p>(pub &'s SearchedFunction<'s, 'p>);

impl<'p> OperandClashes<'_, 'p> {
    pub fn at(&self, value: &'p TypedExpr) -> Vec<Diagnostic> {
        let Some(call) = PassedCall::of(value) else {
            return Vec::new();
        };
        let mut found = self.dropped_locals(&call);
        let uses = self.uses_of_changed_places(&call);
        if (found.is_empty() && uses.is_empty()) || !self.holds_each_operand(&call) {
            return Vec::new();
        }
        if !self.0.forms.reads_a_part(value) {
            found.extend(uses);
        }
        found
    }

    fn holds_each_operand(&self, call: &PassedCall<'p>) -> bool {
        self.0.places.called_function(call.callee).is_some()
            || self.0.forms.holds_each_operand(call)
    }

    fn uses_of_changed_places(&self, call: &PassedCall<'p>) -> Vec<Diagnostic> {
        (call.arguments.iter().enumerate())
            .filter_map(|(position, argument)| {
                let closure = argument.value.lambda_value()?;
                Some((position + 1, self.0.places.changed_by(closure)))
            })
            .flat_map(|(later, changed)| {
                (call.arguments[later..].iter())
                    .filter_map(move |argument| self.clash(&changed, &argument.value))
            })
            .collect()
    }

    fn clash(&self, changed: &[Lending], later: &TypedExpr) -> Option<Diagnostic> {
        LentPlaces::uses_in(later).iter().find_map(|used| {
            changed.iter().find_map(|lent| {
                let access = used.access();
                let conflict = LoanConflict::found(&access, lent, LoanHolder::Call)?;
                Some(conflict.diagnostic(&self.0.program.bindings))
            })
        })
    }

    fn dropped_locals(&self, call: &PassedCall<'p>) -> Vec<Diagnostic> {
        (call.arguments.iter())
            .filter_map(|argument| match &argument.value.kind {
                TypedExprKind::Control(TypedControl::Block(block)) => self.dropped_by(block),
                _ => None,
            })
            .collect()
    }

    fn dropped_by(&self, block: &'p TypedBlock) -> Option<Diagnostic> {
        let closure = block.tail()?.lambda_value()?;
        let binders: Vec<_> = block.let_bindings().map(|(binder, _)| binder).collect();
        let owned = self.0.places.owned_by(&binders, closure);
        let lent = owned.first()?;
        let dropped = DroppedValue::BlockLocal(lent.lent().span());
        Some(OwnershipProblems::local_borrow(dropped.span(), &dropped))
    }
}
