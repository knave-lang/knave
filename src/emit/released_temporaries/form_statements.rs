use super::hoisted_arguments::HoistedArguments;
use super::update_block::UpdateBlock;
use crate::emit::carried_step::PlaceUse;
use crate::emit::owner_rules::OwnerRules;
use crate::emit::template::call_layout::TemplateCallLayout;
use crate::emit::written_type_call::WrittenTypeCall;
use crate::types::owners::{Loan, TemporaryScope};
use crate::types::{
    BorrowingTypes, PassedCall, TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedPattern,
};

#[derive(Clone, Copy)]
pub struct FormStatements<'r, 'p> {
    rules: &'r OwnerRules<'p>,
}

impl<'r, 'p> FormStatements<'r, 'p> {
    pub fn new(rules: &'r OwnerRules<'p>) -> Self {
        Self { rules }
    }

    pub fn have_nothing_to_own(self, form: &TypedExpr) -> bool {
        PassedCall::of(form).is_some_and(|call| {
            Self::is_leaf(call.callee)
                && (call.arguments.iter()).all(|argument| Self::is_leaf(&argument.value))
        })
    }

    pub fn end_temporaries(self, form: &TypedExpr) -> bool {
        match &form.kind {
            TypedExprKind::Control(_) => !self.are_left_out(form),
            TypedExprKind::Call(callee, _) => TypedLambda::inlinable_literal(callee).is_some(),
            _ => false,
        }
    }

    pub fn may_lend(self, path: &[&TypedExpr]) -> bool {
        path.split_last().is_some_and(|(form, outer_forms)| {
            self.rules.program().type_holds_borrow(&form.ty)
                || self.may_give_out_a_closure(form)
                || PlaceUse::within(outer_forms).lends(form)
        })
    }

    pub fn scrutinee_of_unsure_arms(self, form: &TypedExpr) -> Option<&TypedExpr> {
        match &form.kind {
            TypedExprKind::Control(TypedControl::Match(matched))
                if TypedPattern::sole_sure_arm(matched, self.rules.program()).is_none() =>
            {
                Some(&matched.value)
            }
            _ => None,
        }
    }

    fn may_give_out_a_closure(self, form: &TypedExpr) -> bool {
        let types = BorrowingTypes::of(self.rules.program());
        self.end_temporaries(form) && types.may_carry_borrow(&form.ty)
    }

    pub fn hold_their_own_owners(self, form: &TypedExpr) -> bool {
        let has_its_own_body = matches!(
            form.kind,
            TypedExprKind::Fn(_)
                | TypedExprKind::Control(TypedControl::Block(_) | TypedControl::Match(_))
        );
        has_its_own_body && !self.are_left_out(form)
    }

    pub fn loans<'e>(self, form: &'e TypedExpr, layout: &TemplateCallLayout) -> Vec<Loan<'e>> {
        match PassedCall::of(form) {
            Some(call) if self.surround_an_argument(form, call, layout) => {
                Self::argument_loans(call, layout)
            }
            None if UpdateBlock::is_written_for(form) => Self::operand_loans(form),
            _ => Vec::new(),
        }
    }

    fn is_leaf(operand: &TypedExpr) -> bool {
        matches!(operand.kind, TypedExprKind::Leaf(_))
    }

    fn are_left_out(self, form: &TypedExpr) -> bool {
        WrittenTypeCall::of_rules(self.rules).emits_alone(form)
    }

    fn surround_an_argument(
        self,
        form: &TypedExpr,
        call: PassedCall<'_>,
        layout: &TemplateCallLayout,
    ) -> bool {
        !layout.enclosed_arguments().are_empty()
            || UpdateBlock::is_written_for(form)
            || !HoistedArguments::of(self.rules, call).are_empty()
    }

    fn argument_loans<'e>(call: PassedCall<'e>, layout: &TemplateCallLayout) -> Vec<Loan<'e>> {
        (call.arguments.iter().enumerate())
            .filter(|(position, _)| !layout.defers_argument(*position))
            .map(|(_, argument)| Loan::of_argument(argument))
            .collect()
    }

    fn operand_loans(form: &TypedExpr) -> Vec<Loan<'_>> {
        (form.children().into_iter())
            .map(|operand| Loan::Operand(operand, TemporaryScope::Statement))
            .collect()
    }
}
