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
use crate::ownership::loans::scopes::lasting_temporary::{LastingTemporary, TemporaryStorage};
use crate::ownership::promoted_constants::PromotedConstants;
use crate::ownership::returned::{ComputedValues, ReturnedTemporaries, RunningDefinitions};
use crate::types::{
    DeclaredTypes, DefinitionTable, TypedBinder, TypedControl, TypedDefinition, TypedExpr,
    TypedExprKind, TypedProgram, TypedStructExpr,
};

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
                let dropped = self.dropped_temporary(temporary)?;
                (temporary.value.span, dropped, None)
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

    fn dropped_temporary(&self, temporary: LastingTemporary<'_>) -> Option<DroppedValue> {
        let LastingTemporary { value, storage } = temporary;
        let is_dropped = !self.rules.drops().places().are_named_by(value)
            && (storage == TemporaryStorage::Owner || !self.may_be_promoted(value));
        is_dropped.then_some(DroppedValue::Temporary(value.span))
    }

    fn may_be_promoted(&self, value: &TypedExpr) -> bool {
        PromotedConstants::new(self.program).is_promoted(value)
            || self.may_be_promoted_by_its_parts(value)
    }

    fn may_be_promoted_by_its_parts(&self, value: &TypedExpr) -> bool {
        let is_made_of_parts = matches!(
            value.kind,
            TypedExprKind::Struct(TypedStructExpr::New(..)) | TypedExprKind::Variant(..)
        );
        is_made_of_parts
            && !self.rules.owned_types().move_when_read(&value.ty)
            && !self.is_computed(value)
            && !Self::has_a_branching_part(value)
    }

    fn is_computed(&self, value: &TypedExpr) -> bool {
        let definitions = DefinitionTable::of(self.program);
        ComputedValues::new(self.program, RunningDefinitions::new(&definitions)).include(value)
    }

    fn has_a_branching_part(value: &TypedExpr) -> bool {
        (value.children().into_iter()).any(|part| match &part.kind {
            TypedExprKind::Control(TypedControl::If(..)) => true,
            TypedExprKind::Control(TypedControl::Match(matched)) => matched.arms.len() > 1,
            TypedExprKind::Struct(_) | TypedExprKind::Variant(..) => {
                Self::has_a_branching_part(part)
            }
            _ => false,
        })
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
