use super::effects::Effects;
use super::loan_place::LoanPlace;
use crate::types::typed::TypedExpr;

pub struct ArgumentChanges {
    effects: Vec<Effects>,
}

impl ArgumentChanges {
    pub(super) fn new(effects: Vec<Effects>) -> Self {
        Self { effects }
    }

    pub fn reach(&self, read: &TypedExpr) -> bool {
        LoanPlace::read_by(read)
            .is_some_and(|read| self.effects.iter().any(|effects| effects.change(&read)))
    }

    pub fn reads_in<'e>(&self, expr: &'e TypedExpr) -> Vec<&'e TypedExpr> {
        if self.reach(expr) {
            return vec![expr];
        }
        (expr.children().into_iter())
            .flat_map(|child| self.reads_in(child))
            .collect()
    }
}
