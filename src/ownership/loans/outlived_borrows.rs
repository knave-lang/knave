use super::body_facts::BodyFacts;
use super::labeled_spans::LabeledSpans;
use super::lending_parameter::LendingParameters;
use super::loan_problems::LoanProblem;
use super::loan_rules::LoanRules;
use super::outlived_borrow_problems::{KeptBorrow, OutlivedBorrow, OutlivedBorrowProblems};
use super::outlived_loans::{OutlivedLoan, OutlivedStorage};
use super::stored_values::KeptBy;
use crate::core::{BindingArena, BindingId};
use crate::ownership::block_calls::DefinitionLocals;
use crate::ownership::dropped_value::DroppedValue;
use crate::ownership::promoted_constants::PromotedConstants;
use crate::types::{DeclaredTypes, TypedBinder, TypedExpr, TypedProgram};

pub struct OutlivedBorrows<'b> {
    program: &'b TypedProgram,
    rules: &'b LoanRules<'b>,
    definition: &'b TypedExpr,
}

impl<'b> OutlivedBorrows<'b> {
    pub fn new(
        program: &'b TypedProgram,
        rules: &'b LoanRules<'b>,
        definition: &'b TypedExpr,
    ) -> Self {
        Self {
            program,
            rules,
            definition,
        }
    }

    pub fn problems(&self, facts: &BodyFacts<'_>, labeled: &LabeledSpans) -> Vec<LoanProblem> {
        (facts.outlived_loans().iter())
            .filter_map(|outlived| self.borrow(outlived))
            .filter(|borrow| !labeled.cover_any(&[borrow.borrowed, borrow.dropped.span()]))
            .map(|borrow| LoanProblem::conflict(OutlivedBorrowProblems::outlived(borrow)))
            .collect()
    }

    fn borrow(&self, outlived: &OutlivedLoan<'_>) -> Option<OutlivedBorrow> {
        let (borrowed, dropped, name) = match outlived.lent {
            OutlivedStorage::Local { local, borrowed } => {
                let dropped = self.dropped_local(local)?;
                (borrowed, dropped, Some(self.name(local.binding)))
            }
            OutlivedStorage::Temporary(value) => {
                let dropped = self.dropped_temporary(value)?;
                (value.span, dropped, None)
            }
        };
        Some(OutlivedBorrow {
            borrowed,
            dropped,
            name,
            taken: LendingParameters::new(self.rules, self.bindings(), self.definition)
                .taking(borrowed),
            kept: self.kept(outlived.kept),
        })
    }

    fn dropped_local(&self, local: &TypedBinder) -> Option<DroppedValue> {
        let declared = DeclaredTypes::new(self.program.declarations.types());
        let owns_its_value = !local.ty.is_reference() && !declared.is_held_as_view(&local.ty);
        (owns_its_value && !self.reuses_a_local(local.binding))
            .then_some(DroppedValue::BlockLocal(local.span))
    }

    fn reuses_a_local(&self, parameter: BindingId) -> bool {
        DefinitionLocals::of(self.program, self.definition)
            .reused_by(parameter)
            .is_some()
    }

    fn dropped_temporary(&self, value: &TypedExpr) -> Option<DroppedValue> {
        self.is_dropped_as_a_temporary(value)
            .then_some(DroppedValue::Temporary(value.span))
    }

    fn is_dropped_as_a_temporary(&self, value: &TypedExpr) -> bool {
        !PromotedConstants::new(self.program).is_promoted(value)
            && !self.rules.drops().places().are_named_by(value)
    }

    fn kept(&self, kept: KeptBy) -> KeptBorrow {
        match kept {
            KeptBy::Value => KeptBorrow::Value,
            KeptBy::Local { local, used } => KeptBorrow::Local {
                name: self.name(local),
                used,
            },
        }
    }

    fn name(&self, binding: BindingId) -> String {
        self.bindings().get(binding).name().to_string()
    }

    fn bindings(&self) -> &'b BindingArena {
        &self.program.bindings
    }
}
