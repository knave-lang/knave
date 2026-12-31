use self::matched_temporaries::MatchedTemporaries;
use super::emitted_value::EmittedValue;
use super::lent_temporaries::LentTemporaries;
use super::lifted_value::LiftedValue;
use super::locals::LocalNames;
use super::plan::EmitPlan;
use crate::types::{TypedExpr, TypedMatch, TypedProgram};

mod matched_temporaries;

pub struct ScopedLifts<'p, 'n> {
    program: &'p TypedProgram,
    plan: &'p EmitPlan<'p>,
    locals: &'n mut LocalNames,
}

impl<'p, 'n> ScopedLifts<'p, 'n> {
    pub fn new(
        program: &'p TypedProgram,
        plan: &'p EmitPlan<'p>,
        locals: &'n mut LocalNames,
    ) -> Self {
        Self {
            program,
            plan,
            locals,
        }
    }

    pub fn lift<'v, T: EmittedValue>(self, value: &'v T) -> LiftedValue<'v, T> {
        let declared = self.locals.declared().clone();
        let mut names = |base: &str| self.locals.temporary(base);
        LentTemporaries::new(self.program, self.plan, &mut names)
            .after_declaring(declared)
            .lift(value)
    }

    pub fn lift_matched<'v>(self, matched: &'v TypedMatch) -> LiftedValue<'v, TypedExpr> {
        let mut names = |base: &str| self.locals.temporary(base);
        MatchedTemporaries::new(self.program, self.plan, &mut names).lift(matched)
    }
}
