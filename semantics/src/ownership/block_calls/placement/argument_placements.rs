use super::argument_lender::ArgumentLender;
use super::argument_lenders::ArgumentLenders;
use super::argument_placement::ArgumentPlacement;
use super::call_scope::CallScope;
use super::certain_uses::CertainUses;
use crate::ownership::block_calls::conflicting_arguments::ConflictingArguments;
use crate::types::{PassedCall, TypedExpr};

pub struct ArgumentPlacements<'s, 'p> {
    scope: &'s dyn CallScope<'p>,
}

impl<'s, 'p> ArgumentPlacements<'s, 'p> {
    pub fn within(scope: &'s dyn CallScope<'p>) -> Self {
        Self { scope }
    }

    pub fn of(&self, call: PassedCall<'_>) -> Option<Vec<ArgumentPlacement>> {
        let conflicts = ConflictingArguments::of(call);
        let last = conflicts.last(
            |local| self.scope.is_mutable(local),
            CertainUses::of(self.scope.program()),
        )?;
        let placements = (call.arguments.iter().enumerate())
            .map(|(position, argument)| {
                if !conflicts.binds_first(position, last) {
                    ArgumentPlacement::InTheCall
                } else if conflicts.takes_mutably(position) {
                    self.of_a_computed_loan(&argument.value)
                } else {
                    ArgumentPlacement::AfterItsTemporaries
                }
            })
            .collect();
        Some(placements)
    }

    fn of_a_computed_loan(&self, loan: &TypedExpr) -> ArgumentPlacement {
        match ArgumentLenders::new(self.scope).of(loan) {
            ArgumentLender::Caller => ArgumentPlacement::BeforeTheCall,
            ArgumentLender::Argument => ArgumentPlacement::AfterItsTemporaries,
            ArgumentLender::Unknown => ArgumentPlacement::InTheCall,
        }
    }
}
