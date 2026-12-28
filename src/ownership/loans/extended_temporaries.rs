use super::loan_place::LoanPlace;
use crate::types::TypedExpr;
use crate::types::owners::{LendingExpression, Loan, TemporaryScope, TemporaryValue};

#[derive(Default)]
pub struct ExtendedTemporaries<'e> {
    found: Vec<&'e TypedExpr>,
}

impl<'e> ExtendedTemporaries<'e> {
    pub fn of(value: &'e TypedExpr) -> Vec<&'e TypedExpr> {
        let mut search = Self::default();
        search.loans_of(value);
        search.found
    }

    fn loans_of(&mut self, value: &'e TypedExpr) {
        LendingExpression::new(value)
            .for_each_loan(TemporaryScope::Binding, |loan| self.take(loan));
    }

    fn take(&mut self, loan: Loan<'e>) {
        match loan {
            Loan::Operand(value, TemporaryScope::Binding) => self.loans_of(value),
            Loan::Place(value, TemporaryScope::Binding) => {
                let owner = LoanPlace::owner_at_the_root(value);
                if TemporaryValue::is_built_by(owner) {
                    self.found.push(owner);
                }
                self.loans_of(value);
            }
            _ => {}
        }
    }
}
