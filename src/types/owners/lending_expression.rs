use std::convert::Infallible;
use std::ops::ControlFlow;

use super::loan::Loan;
use super::temporary_scope::TemporaryScope;
use crate::types::{
    Borrow, PassedCall, TypedArgument, TypedBlock, TypedBodyItem, TypedControl, TypedExpr,
    TypedExprKind, TypedStructExpr,
};

#[derive(Clone, Copy)]
pub struct LendingExpression<'e> {
    expr: &'e TypedExpr,
}

impl<'e> LendingExpression<'e> {
    pub fn new(expr: &'e TypedExpr) -> Self {
        Self { expr }
    }

    pub fn may_lend(self) -> bool {
        self.try_each_loan(TemporaryScope::Statement, &mut |loan| {
            if Self::loan_may_lend(&loan) {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        })
        .is_break()
    }

    fn loan_may_lend(loan: &Loan<'e>) -> bool {
        match loan {
            Loan::Temporary(_) => true,
            Loan::Operand(operand, _) | Loan::Place(operand, _) => {
                let operand = Self::new(operand);
                operand.borrowed_temporary().is_some() || operand.may_lend()
            }
            Loan::Through(borrow) => Self::loan_may_lend(&Self::new(borrow).loan_through()),
        }
    }

    pub fn for_each_loan(self, scope: TemporaryScope, mut lend: impl FnMut(usize, Loan<'e>)) {
        let mut position = 0;
        let _: ControlFlow<Infallible> = self.try_each_loan(scope, &mut |loan| {
            lend(position, loan);
            position += 1;
            ControlFlow::Continue(())
        });
    }

    pub fn argument_lends_a_temporary(argument: &'e TypedArgument) -> bool {
        Self::loan_may_lend(&Self::argument_loan(argument))
    }

    pub fn borrowed_temporary(self) -> Option<&'e TypedExpr> {
        match &self.expr.kind {
            TypedExprKind::Borrow(_, value)
                if Self::is_temporary(value)
                    && (value.ty != self.expr.ty || Self::reads_through_a_dereference(value)) =>
            {
                Some(value)
            }
            _ => None,
        }
    }

    fn reads_through_a_dereference(value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Deref(_) => true,
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => {
                Self::reads_through_a_dereference(owner)
            }
            _ => false,
        }
    }

    pub fn borrows_a_borrow(self) -> bool {
        matches!(&self.expr.kind, TypedExprKind::Borrow(_, value) if Self::is_borrow(value))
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
        match &self.expr.kind {
            _ if let Some(PassedCall { arguments, .. }) = PassedCall::of(self.expr) => arguments
                .iter()
                .try_for_each(|argument| lend(Self::argument_loan(argument))),
            TypedExprKind::Borrow(_, value) => lend(Loan::Place(value, scope)),
            TypedExprKind::Variant(_, values, _) => values
                .iter()
                .try_for_each(|value| lend(Loan::Operand(value, scope))),
            TypedExprKind::Struct(structure) => self.struct_loans(structure, scope, lend),
            TypedExprKind::Try { value, .. } => {
                lend(Loan::Operand(value, TemporaryScope::Statement))
            }
            TypedExprKind::Control(control) => Self::control_loans(control, scope, lend),
            _ => ControlFlow::Continue(()),
        }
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
            TypedControl::Block(block) => Self::block_loans(block, scope, lend),
            TypedControl::Match(matched) => {
                lend(Loan::Operand(&matched.value, TemporaryScope::Statement))?;
                matched
                    .arms
                    .iter()
                    .try_for_each(|arm| Self::block_loans(&arm.body, scope, lend))
            }
        }
    }

    fn block_loans<B>(
        block: &'e TypedBlock,
        scope: TemporaryScope,
        lend: &mut impl FnMut(Loan<'e>) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        block
            .items
            .iter()
            .filter_map(|item| match item {
                TypedBodyItem::Let(_, value) => Some(value),
                TypedBodyItem::Expr(_) => None,
            })
            .try_for_each(|bound| lend(Loan::Operand(bound, TemporaryScope::Statement)))?;
        block.tail().map_or(ControlFlow::Continue(()), |tail| {
            lend(Loan::Operand(tail, scope))
        })
    }

    fn argument_loan(argument: &'e TypedArgument) -> Loan<'e> {
        if Self::lends_temporary(argument) {
            Loan::Temporary(&argument.value)
        } else if matches!(argument.borrow, Borrow::Shared | Borrow::Mutable) {
            Loan::Place(&argument.value, TemporaryScope::Statement)
        } else {
            Loan::Operand(&argument.value, TemporaryScope::Statement)
        }
    }

    fn owner_loan(self, owner: &'e TypedExpr, scope: TemporaryScope) -> Loan<'e> {
        if scope == TemporaryScope::Statement && self.lends_owner(owner) {
            Loan::Temporary(owner)
        } else {
            Self::read_loan(owner)
        }
    }

    fn read_loan(owner: &'e TypedExpr) -> Loan<'e> {
        if Self::new(owner).borrows_a_borrow() {
            Loan::Through(owner)
        } else {
            Loan::Place(owner, TemporaryScope::Statement)
        }
    }

    fn lends_temporary(argument: &TypedArgument) -> bool {
        argument.borrow == Borrow::Shared
            && !argument.value.ty.is_reference()
            && Self::is_temporary(&argument.value)
    }

    fn lends_owner(self, owner: &'e TypedExpr) -> bool {
        let borrows_a_temporary = Self::new(owner).borrowed_temporary().is_some();
        self.expr.ty.is_reference()
            && !owner.ty.is_reference()
            && !borrows_a_temporary
            && Self::is_temporary(owner)
    }

    fn is_borrow(value: &TypedExpr) -> bool {
        matches!(value.kind, TypedExprKind::Borrow(..))
    }

    fn is_temporary(value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Leaf(_) | TypedExprKind::Deref(_) => false,
            TypedExprKind::Borrow(..) => true,
            _ => !value.is_place(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LendingExpression;
    use crate::types::TypedProgramFixture;

    struct LendingFixture {
        program: TypedProgramFixture,
    }

    impl LendingFixture {
        const SOURCE: &str = "
            (defstruct label :text (ref str))
            (defstruct note :body string)
            (type first-letter (fn ((ref str)) (ref str)))
            (defn first-letter (text) (subs text 0 1))
            (type announced (fn ((ref str)) string))
            (defn announced (text) (str text))
            (defn lent-argument () (local t (first-letter (as-str (announced \"a\")))) t)
            (defn named-argument (text) (local t (first-letter text)) t)
            (defn scrutinee-borrow () (local t (match (ref (announced \"ab\")) (x (first-letter x)))) t)
            (defn written-borrow () (local t (ref (announced \"a\"))) t)
            (defn field-of-temporary () (local t (first-letter (:text (->label :text \"a\")))) t)
            (defn plain-number () (local n (+ 1 2)) n)
            (defn borrow-of-a-read-field () (local t (ref (:body (->note :body (str \"a\"))))) t)
            (defn borrow-of-a-field-read-behind-a-dereference ()
              (local t (ref (:text (deref (ref (->label :text \"a\")))))) t)
            (type pick-label (fn ((ref label)) (ref label)))
            (defn pick-label (tag) tag)
            (defn field-of-a-returned-reference (tag) (local t (first-letter (:text (pick-label tag)))) t)
            (defn block-local () (local t (do (local s (first-letter (as-str (announced \"a\")))) s)) t)
            (defn main ())";

        fn new() -> Self {
            Self {
                program: TypedProgramFixture::new(Self::SOURCE),
            }
        }

        fn may_lend(&self, function: &str) -> bool {
            LendingExpression::new(self.program.last_let_value(function)).may_lend()
        }

        fn borrows_a_temporary(&self, function: &str) -> bool {
            LendingExpression::new(self.program.last_let_value(function))
                .borrowed_temporary()
                .is_some()
        }
    }

    #[test]
    fn a_call_on_a_temporary_may_lend() {
        assert!(LendingFixture::new().may_lend("lent-argument"));
    }

    #[test]
    fn a_borrow_of_a_field_read_as_a_borrow_borrows_no_temporary() {
        let fixture = LendingFixture::new();
        assert!(fixture.borrows_a_temporary("written-borrow"));
        assert!(!fixture.borrows_a_temporary("borrow-of-a-read-field"));
    }

    #[test]
    fn a_borrow_of_a_field_read_behind_a_dereference_borrows_a_temporary() {
        let fixture = LendingFixture::new();
        assert!(fixture.borrows_a_temporary("borrow-of-a-field-read-behind-a-dereference"));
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
    fn names_the_temporary_a_written_borrow_takes() {
        assert!(LendingFixture::new().borrows_a_temporary("written-borrow"));
    }

    #[test]
    fn a_match_is_not_itself_a_borrowed_temporary() {
        assert!(!LendingFixture::new().borrows_a_temporary("scrutinee-borrow"));
    }

    #[test]
    fn a_field_read_through_a_returned_reference_lends_nothing() {
        assert!(!LendingFixture::new().may_lend("field-of-a-returned-reference"));
    }

    #[test]
    fn a_block_local_on_a_temporary_may_lend() {
        assert!(LendingFixture::new().may_lend("block-local"));
    }
}
