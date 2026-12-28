use std::convert::Infallible;
use std::ops::ControlFlow;

use super::block_loans::BlockLoans;
use super::called_body::CalledBody;
use super::copied_borrows::CopiedBorrows;
use super::loan::Loan;
use super::temporary_scope::TemporaryScope;
use super::written_borrow::WrittenBorrow;
use crate::types::{
    PassedCall, TypedArgument, TypedControl, TypedExpr, TypedExprKind, TypedStructExpr,
};

#[derive(Clone, Copy)]
pub struct LendingExpression<'h, 'e> {
    expr: &'e TypedExpr,
    copied_borrows: Option<&'h dyn CopiedBorrows>,
}

impl<'h, 'e> LendingExpression<'h, 'e> {
    pub fn new(expr: &'e TypedExpr) -> Self {
        Self {
            expr,
            copied_borrows: None,
        }
    }

    pub fn with_copied_borrows(expr: &'e TypedExpr, copied_borrows: &'h dyn CopiedBorrows) -> Self {
        Self {
            expr,
            copied_borrows: Some(copied_borrows),
        }
    }

    fn of(self, expr: &'e TypedExpr) -> Self {
        Self { expr, ..self }
    }

    pub fn may_lend(self) -> bool {
        !matches!(self.expr.kind, TypedExprKind::Leaf(_))
            && self
                .try_each_loan(TemporaryScope::Statement, &mut |loan| {
                    self.stop_at_a_loan(&loan)
                })
                .is_break()
    }

    fn loan_may_lend(self, loan: &Loan<'e>) -> bool {
        match loan {
            Loan::Temporary(_) => true,
            Loan::Operand(operand, _) | Loan::Place(operand, _) => {
                let temporary = WrittenBorrow::of(operand).and_then(WrittenBorrow::temporary);
                temporary.is_some() || self.of(operand).may_lend()
            }
            Loan::Through(borrow) => self.loan_may_lend(&self.of(borrow).loan_through()),
            Loan::Called(called) => BlockLoans::of_called(*called)
                .try_each(&mut |loan| self.stop_at_a_loan(&loan))
                .is_break(),
        }
    }

    fn stop_at_a_loan(self, loan: &Loan<'e>) -> ControlFlow<()> {
        if self.loan_may_lend(loan) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }

    pub fn for_each_loan(self, scope: TemporaryScope, mut lend: impl FnMut(Loan<'e>)) {
        let _: ControlFlow<Infallible> = self.try_each_loan(scope, &mut |loan| {
            lend(loan);
            ControlFlow::Continue(())
        });
    }

    pub fn argument_lends_a_temporary(argument: &'e TypedArgument) -> bool {
        Self::new(&argument.value).loan_may_lend(&Loan::of_argument(argument))
    }

    pub fn loan_through(self) -> Loan<'e> {
        match &self.expr.kind {
            TypedExprKind::Borrow(_, value) => Self::read_loan(value),
            _ => Loan::Operand(self.expr, TemporaryScope::Statement),
        }
    }

    fn try_each_loan<B>(
        self,
        scope: TemporaryScope,
        lend: &mut impl FnMut(Loan<'e>) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        match PassedCall::of(self.expr) {
            Some(call) => Self::call_loans(call, scope, lend),
            None => self.form_loans(scope, lend),
        }
    }

    fn form_loans<B>(
        self,
        scope: TemporaryScope,
        lend: &mut impl FnMut(Loan<'e>) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        match &self.expr.kind {
            TypedExprKind::Borrow(_, value) => lend(Loan::Place(value, scope)),
            TypedExprKind::Variant(_, values, _) => values
                .iter()
                .try_for_each(|value| lend(Loan::Operand(value, scope))),
            TypedExprKind::Struct(structure) => self.struct_loans(structure, scope, lend),
            TypedExprKind::Try { value, .. } => {
                lend(Loan::Operand(value, TemporaryScope::Statement))
            }
            TypedExprKind::Control(control) => Self::control_loans(control, scope, lend),
            TypedExprKind::Deref(reference) => self.copied_loans(reference, lend),
            _ => ControlFlow::Continue(()),
        }
    }

    fn call_loans<B>(
        PassedCall { callee, arguments }: PassedCall<'e>,
        scope: TemporaryScope,
        lend: &mut impl FnMut(Loan<'e>) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        lend(match CalledBody::of(callee, scope) {
            Some(called) => Loan::Called(called),
            None => Loan::Operand(callee, TemporaryScope::Statement),
        })?;
        (arguments.iter()).try_for_each(|argument| lend(Loan::of_argument(argument)))
    }

    fn struct_loans<B>(
        self,
        structure: &'e TypedStructExpr,
        scope: TemporaryScope,
        lend: &mut impl FnMut(Loan<'e>) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        match structure {
            TypedStructExpr::New(_, fields) => fields
                .iter()
                .try_for_each(|(_, value)| lend(Loan::Operand(value, scope))),
            TypedStructExpr::Field(owner, _) => lend(self.owner_loan(owner, scope)),
            _ => ControlFlow::Continue(()),
        }
    }

    fn control_loans<B>(
        control: &'e TypedControl,
        scope: TemporaryScope,
        lend: &mut impl FnMut(Loan<'e>) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        match control {
            TypedControl::If(_, then, otherwise) => {
                lend(Loan::Operand(then, scope))?;
                lend(Loan::Operand(otherwise, scope))
            }
            TypedControl::Block(block) => BlockLoans::new(block, scope).try_each(lend),
            TypedControl::Match(matched) => {
                lend(Loan::Operand(&matched.value, TemporaryScope::Statement))?;
                matched
                    .arms
                    .iter()
                    .try_for_each(|arm| BlockLoans::new(&arm.body, scope).try_each(lend))
            }
        }
    }

    fn owner_loan(self, owner: &'e TypedExpr, scope: TemporaryScope) -> Loan<'e> {
        if scope == TemporaryScope::Statement && self.lends_owner(owner) {
            Loan::Temporary(owner)
        } else {
            Self::read_loan(owner)
        }
    }

    fn copied_loans<B>(
        self,
        reference: &'e TypedExpr,
        lend: &mut impl FnMut(Loan<'e>) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        if self.may_copy_a_borrow() {
            lend(Self::copied_loan(reference))
        } else {
            ControlFlow::Continue(())
        }
    }

    fn may_copy_a_borrow(self) -> bool {
        (self.copied_borrows).is_some_and(|borrows| borrows.may_copy_a_borrow(&self.expr.ty))
    }

    fn copied_loan(reference: &'e TypedExpr) -> Loan<'e> {
        if WrittenBorrow::of(reference).is_some() {
            Loan::Through(reference)
        } else {
            Loan::Operand(reference, TemporaryScope::Statement)
        }
    }

    fn read_loan(owner: &'e TypedExpr) -> Loan<'e> {
        if WrittenBorrow::of(owner).is_some_and(WrittenBorrow::borrows_a_borrow) {
            Loan::Through(owner)
        } else {
            Loan::Place(owner, TemporaryScope::Statement)
        }
    }

    fn lends_owner(self, owner: &'e TypedExpr) -> bool {
        self.expr.ty.is_reference() && !owner.ty.is_reference() && Loan::is_temporary(owner)
    }
}

#[cfg(test)]
mod tests {
    use super::LendingExpression;
    use crate::types::TypedProgramFixture;
    use crate::types::owners::HeldBorrows;

    struct LendingFixture {
        program: TypedProgramFixture,
    }

    impl LendingFixture {
        const SOURCE: &str = "
            (defstruct label :text (ref str))
            (type first-letter (fn ((ref str)) (ref str)))
            (defn first-letter (text) (subs text 0 1))
            (type announced (fn ((ref str)) string))
            (defn announced (text) (str text))
            (defn lent-argument () (local t (first-letter (as-str (announced \"a\")))) t)
            (defn teller (text) (fn (n) (println n) text))
            (defn called-value () (local t ((teller (as-str (announced \"a\"))) 1)) t)
            (defn named-argument (text) (local t (first-letter text)) t)
            (defn scrutinee-borrow () (local t (match (ref (announced \"ab\")) (x (first-letter x)))) t)
            (defn written-borrow () (local t (ref (announced \"a\"))) t)
            (defn field-of-temporary () (local t (first-letter (:text (->label :text \"a\")))) t)
            (defn plain-number () (local n (+ 1 2)) n)
            (type pick-label (fn ((ref label)) (ref label)))
            (defn pick-label (tag) tag)
            (defn field-of-a-returned-reference (tag) (local t (first-letter (:text (pick-label tag)))) t)
            (defn block-local () (local t (do (local s (first-letter (as-str (announced \"a\")))) s)) t)
            (def kept-text (rust \"keep({0})\" (where ('a) (fn ((ref 'a str)) (ref 'a (ref 'a str))))))
            (defn copied-text () (local t (deref (kept-text (as-str (announced \"a\"))))) t)
            (defn copied-written-borrow () (local t (deref (ref (as-str (announced \"a\"))))) t)
            (defn copied-from-a-local (text) (local t (deref (ref (first-letter text)))) t)
            (def kept-size (rust \"size({0})\" (fn ((ref str)) (ref int))))
            (defn copied-number () (local n (deref (kept-size (as-str (announced \"a\"))))) n)
            (defn main ())";

        fn new() -> Self {
            Self {
                program: TypedProgramFixture::new(Self::SOURCE),
            }
        }

        fn may_lend(&self, function: &str) -> bool {
            let held = HeldBorrows::new(self.program.program());
            LendingExpression::with_copied_borrows(self.program.last_let_value(function), &held)
                .may_lend()
        }
    }

    #[test]
    fn a_call_on_a_temporary_may_lend() {
        assert!(LendingFixture::new().may_lend("lent-argument"));
    }

    #[test]
    fn a_called_value_lends_what_its_own_call_borrows() {
        assert!(LendingFixture::new().may_lend("called-value"));
    }

    #[test]
    fn a_call_on_a_local_lends_nothing() {
        assert!(!LendingFixture::new().may_lend("named-argument"));
    }

    #[test]
    fn a_written_borrow_of_a_scrutinee_may_lend() {
        assert!(LendingFixture::new().may_lend("scrutinee-borrow"));
    }

    #[test]
    fn a_written_borrow_that_rust_extends_lends_nothing() {
        assert!(!LendingFixture::new().may_lend("written-borrow"));
    }

    #[test]
    fn a_field_of_a_temporary_may_lend() {
        assert!(LendingFixture::new().may_lend("field-of-temporary"));
    }

    #[test]
    fn arithmetic_lends_nothing() {
        assert!(!LendingFixture::new().may_lend("plain-number"));
    }

    #[test]
    fn a_field_read_through_a_returned_reference_lends_nothing() {
        assert!(!LendingFixture::new().may_lend("field-of-a-returned-reference"));
    }

    #[test]
    fn a_block_local_on_a_temporary_may_lend() {
        assert!(LendingFixture::new().may_lend("block-local"));
    }

    #[test]
    fn a_borrow_copied_out_of_a_temporary_may_lend() {
        let fixture = LendingFixture::new();
        assert!(fixture.may_lend("copied-text"));
        assert!(fixture.may_lend("copied-written-borrow"));
        assert!(!fixture.may_lend("copied-from-a-local"));
    }

    #[test]
    fn a_search_without_copied_borrows_ends_at_the_copy() {
        let fixture = LendingFixture::new();
        let copied = fixture.program.last_let_value("copied-text");
        assert!(!LendingExpression::new(copied).may_lend());
    }

    #[test]
    fn a_number_copied_out_of_a_temporary_lends_nothing() {
        assert!(!LendingFixture::new().may_lend("copied-number"));
    }
}
