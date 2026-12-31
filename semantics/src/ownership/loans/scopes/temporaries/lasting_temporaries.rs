use super::admitted_owners::AdmittedOwners;
use super::lasting_temporary::{LastingTemporary, TemporaryStorage};
use crate::ownership::loans::loan_place::LoanPlace;
use crate::types::owners::{LendingExpression, Loan, TemporaryScope, TemporaryValue};
use crate::types::{TypedExpr, TypedExprKind, TypedProgram};

pub struct LastingTemporaries<'p, 'e> {
    program: &'p TypedProgram,
    owners: &'p AdmittedOwners<'p>,
    found: Vec<LastingTemporary<'e>>,
}

impl<'p, 'e> LastingTemporaries<'p, 'e> {
    pub fn lent_by(program: &'p TypedProgram, value: &'e TypedExpr) -> Vec<LastingTemporary<'e>> {
        let mut search = Self {
            program,
            owners: &AdmittedOwners::Every,
            found: Vec::new(),
        };
        search.operand(value, TemporaryScope::Binding);
        search.found
    }

    pub fn kept_by_a_match(
        program: &'p TypedProgram,
        owners: &'p AdmittedOwners<'p>,
        value: &'e TypedExpr,
    ) -> Vec<LastingTemporary<'e>> {
        let mut search = Self {
            program,
            owners,
            found: Vec::new(),
        };
        search.loans_of(value, TemporaryScope::Binding);
        search.found
    }

    fn operand(&mut self, operand: &'e TypedExpr, scope: TemporaryScope) {
        self.keep(operand, TemporaryStorage::Unnamed);
        match LendingExpression::new(operand).borrowed_temporary() {
            Some(temporary) if scope == TemporaryScope::Statement => self.owned(temporary),
            Some(temporary) => self.operand(temporary, scope),
            None => {
                self.behind_a_field(operand);
                self.loans_of(operand, scope);
            }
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
        self.keep(temporary, TemporaryStorage::Owner);
        self.found.push(LastingTemporary {
            value: temporary,
            storage: TemporaryStorage::Owner,
        });
        self.operand(temporary, TemporaryScope::Binding);
    }

    fn keep(&mut self, lent: &'e TypedExpr, storage: TemporaryStorage) {
        let value = LoanPlace::owner_at_the_root(lent);
        if TemporaryValue::is_built_by(value) {
            self.found.push(LastingTemporary { value, storage });
        }
    }

    fn loans_of(&mut self, value: &'e TypedExpr, scope: TemporaryScope) {
        if self.program.type_holds_borrow(&value.ty) {
            LendingExpression::new(value).for_each_loan(scope, |loan| self.take(loan));
        }
    }

    fn take(&mut self, loan: Loan<'e>) {
        match loan {
            Loan::Temporary(value) => self.owned(value),
            Loan::Operand(value, scope) | Loan::Place(value, scope) => self.operand(value, scope),
            Loan::Through(borrow) => self.take(LendingExpression::new(borrow).loan_through()),
        }
    }
}
