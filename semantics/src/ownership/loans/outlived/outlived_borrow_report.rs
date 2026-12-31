use super::dropped_temporaries::DroppedTemporaries;
use super::lending_parameter::LendingParameters;
use super::outlived_borrow_problems::{KeptBorrow, OutlivedBorrow, OutlivedBorrowProblems};
use super::outlived_loans::{OutlivedLoan, OutlivedStorage};
use super::reported_result::ReportedResult;
use super::stored_values::KeptBy;
use crate::core::{BindingArena, BindingId};
use crate::ownership::block_calls::DefinitionLocals;
use crate::ownership::dropped_value::DroppedValue;
use crate::ownership::loans::body_facts::BodyFacts;
use crate::ownership::loans::labeled_spans::LabeledSpans;
use crate::ownership::loans::loan_problems::LoanProblem;
use crate::ownership::loans::loan_rules::LoanRules;
use crate::ownership::returned::ReturnedTemporaries;
use crate::types::{DeclaredTypes, DefinitionTable, TypedBinder, TypedDefinition, TypedProgram};

pub struct OutlivedBorrowReport<'b> {
    program: &'b TypedProgram,
    rules: &'b LoanRules<'b>,
    definition: &'b TypedDefinition,
}

impl<'b> OutlivedBorrowReport<'b> {
    pub fn new(
        program: &'b TypedProgram,
        rules: &'b LoanRules<'b>,
        definition: &'b TypedDefinition,
    ) -> Self {
        Self {
            program,
            rules,
            definition,
        }
    }

    pub fn problems(&self, facts: &BodyFacts<'_>, labeled: &LabeledSpans) -> Vec<LoanProblem> {
        let definitions = DefinitionTable::of(self.program);
        let returned =
            ReturnedTemporaries::of(self.program, &definitions).given_out_by(self.definition);
        let reported = ReportedResult::of(self.definition, facts, labeled);
        (facts.outlived().loans().iter())
            .filter(|outlived| !outlived.lent.is_built_from_any(&returned))
            .filter_map(|outlived| self.borrow(outlived))
            .filter(|borrow| !labeled.cover_any(&[borrow.borrowed, borrow.dropped.span()]))
            .filter(|borrow| !reported.holds(borrow))
            .map(|borrow| LoanProblem::conflict(OutlivedBorrowProblems::outlived(borrow)))
            .collect()
    }

    fn borrow(&self, outlived: &OutlivedLoan<'_>) -> Option<OutlivedBorrow> {
        let (borrowed, dropped, name) = match outlived.lent {
            OutlivedStorage::Local { local, borrowed } => {
                let dropped = self.dropped_local(local)?;
                (borrowed, dropped, Some(self.name(local.binding)))
            }
            OutlivedStorage::Temporary(temporary) => {
                let borrowed = temporary.value.span;
                (DroppedTemporaries::new(self.program, self.rules, self.definition)
                    .include(temporary))
                .then_some((borrowed, DroppedValue::Temporary(borrowed), None))?
            }
        };
        Some(OutlivedBorrow {
            borrowed,
            dropped,
            name,
            taken: LendingParameters::new(self.rules, self.bindings(), &self.definition.value)
                .taking(borrowed),
            kept: self.kept(outlived.kept),
        })
    }

    fn dropped_local(&self, local: &TypedBinder) -> Option<DroppedValue> {
        let declared = DeclaredTypes::new(self.program.declarations.types());
        let owns_its_value = !declared.is_held_as_view(&local.ty);
        (owns_its_value && !self.reuses_a_local(local.binding))
            .then_some(DroppedValue::BlockLocal(local.span))
    }

    fn reuses_a_local(&self, parameter: BindingId) -> bool {
        DefinitionLocals::of(self.program, &self.definition.value)
            .reused_by(parameter)
            .is_some()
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
