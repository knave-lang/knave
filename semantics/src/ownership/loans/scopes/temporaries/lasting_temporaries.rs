use super::admitted_owners::AdmittedOwners;
use super::lasting_temporary::{LastingTemporary, TemporaryStorage};
use crate::ownership::loans::loan_place::LoanPlace;
use crate::types::owners::{LendingExpression, Loan, TemporaryScope, TemporaryValue};
use crate::types::{TypedExpr, TypedExprKind, TypedProgram};

pub struct LastingTemporaries<'p, 'e> {
    program: &'p TypedProgram,
    owners: AdmittedOwners<'p>,
    is_held_by_a_let: bool,
    found: Vec<LastingTemporary<'e>>,
}

impl<'p, 'e> LastingTemporaries<'p, 'e> {
    pub fn lent_by(program: &'p TypedProgram, value: &'e TypedExpr) -> Vec<LastingTemporary<'e>> {
        let mut search = Self {
            program,
            owners: AdmittedOwners::Every,
            is_held_by_a_let: true,
            found: Vec::new(),
        };
        search.operand(value, TemporaryScope::Binding);
        search.found
    }

    pub fn kept_by_a_match(
        program: &'p TypedProgram,
        owners: AdmittedOwners<'p>,
        value: &'e TypedExpr,
    ) -> Vec<LastingTemporary<'e>> {
        let mut search = Self {
            program,
            owners,
            is_held_by_a_let: false,
            found: Vec::new(),
        };
        search.loans_of(value, TemporaryScope::Binding);
        search.found
    }

    fn operand(&mut self, operand: &'e TypedExpr, scope: TemporaryScope) {
        if self.is_held_by_a_let {
            self.keep(operand, TemporaryStorage::Unnamed);
        }
        let lending = LendingExpression::new(operand);
        match lending.borrowed_temporary() {
            Some(borrow) if lending.borrows_a_borrow() && !self.owners.include(borrow) => {
                self.operand(borrow, scope);
            }
            Some(temporary) if scope == TemporaryScope::Statement => self.owned(temporary),
            Some(temporary) => self.operand(temporary, scope),
            None => self.lent_by_its_parts(operand, scope),
        }
    }

    fn lent_by_its_parts(&mut self, operand: &'e TypedExpr, scope: TemporaryScope) {
        if scope == TemporaryScope::Binding
            && let Some(borrow) = Self::borrow_read_back(operand)
        {
            return self.operand(borrow, scope);
        }
        self.behind_a_field(operand);
        self.loans_of(operand, scope);
    }

    fn borrow_read_back(operand: &TypedExpr) -> Option<&TypedExpr> {
        let TypedExprKind::Borrow(_, read) = &operand.kind else {
            return None;
        };
        match &read.kind {
            TypedExprKind::Deref(reference)
                if matches!(reference.kind, TypedExprKind::Borrow(..)) =>
            {
                Some(reference)
            }
            _ => None,
        }
    }

    fn behind_a_field(&mut self, field: &'e TypedExpr) {
        if let TypedExprKind::Borrow(_, owner) = &LoanPlace::owner_at_the_root(field).kind {
            self.operand(owner, TemporaryScope::Binding);
        }
    }

    fn owned(&mut self, temporary: &'e TypedExpr) {
        if !self.owners.include(temporary) {
            return self.loans_of(temporary, TemporaryScope::Statement);
        }
        let around = std::mem::replace(&mut self.is_held_by_a_let, true);
        self.keep(temporary, TemporaryStorage::Owner);
        self.found.push(LastingTemporary {
            value: temporary,
            storage: TemporaryStorage::Owner,
        });
        self.operand(temporary, TemporaryScope::Binding);
        self.is_held_by_a_let = around;
    }

    fn keep(&mut self, lent: &'e TypedExpr, storage: TemporaryStorage) {
        let value = LoanPlace::owner_at_the_root(lent);
        if TemporaryValue::is_built_by(value) {
            self.found.push(LastingTemporary { value, storage });
        }
    }

    fn loans_of(&mut self, value: &'e TypedExpr, scope: TemporaryScope) {
        if self.program.type_holds_borrow(&value.ty) {
            LendingExpression::new(value).for_each_loan(scope, |loan| self.take(loan, value));
        }
    }

    fn take(&mut self, loan: Loan<'e>, lender: &'e TypedExpr) {
        let (Loan::Temporary(lent)
        | Loan::Operand(lent, _)
        | Loan::Place(lent, _)
        | Loan::Through(lent)) = loan;
        if self.owners.are_absent_from(lent, lender) {
            return;
        }
        match loan {
            Loan::Temporary(value) => self.owned(value),
            Loan::Operand(value, scope) | Loan::Place(value, scope) => self.operand(value, scope),
            Loan::Through(borrow) => {
                self.take(LendingExpression::new(borrow).loan_through(), borrow);
            }
        }
    }
}
