use super::loan_place::LoanPlace;
use crate::types::owners::{LendingExpression, Loan, TemporaryScope, TemporaryValue};
use crate::types::{TypedExpr, TypedProgram};

pub struct LastingTemporaries<'p, 'e> {
    program: &'p TypedProgram,
    found: Vec<&'e TypedExpr>,
}

impl<'p, 'e> LastingTemporaries<'p, 'e> {
    pub fn lent_by(program: &'p TypedProgram, value: &'e TypedExpr) -> Vec<&'e TypedExpr> {
        let mut search = Self {
            program,
            found: Vec::new(),
        };
        search.operand(value);
        search.found
    }

    fn operand(&mut self, operand: &'e TypedExpr) {
        let owner = LoanPlace::owner_at_the_root(operand);
        if TemporaryValue::is_built_by(owner) {
            self.found.push(owner);
        }
        match LendingExpression::new(operand).borrowed_temporary() {
            Some(temporary) => self.operand(temporary),
            None => self.loans_of(operand),
        }
    }

    fn loans_of(&mut self, value: &'e TypedExpr) {
        if self.program.type_holds_borrow(&value.ty) {
            LendingExpression::new(value)
                .for_each_loan(TemporaryScope::Binding, |loan| self.take(loan));
        }
    }

    fn take(&mut self, loan: Loan<'e>) {
        match loan {
            Loan::Temporary(value) | Loan::Operand(value, _) | Loan::Place(value, _) => {
                self.operand(value)
            }
            Loan::Through(borrow) => self.take(LendingExpression::new(borrow).loan_through()),
        }
    }
}
