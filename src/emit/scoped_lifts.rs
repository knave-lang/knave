use super::emitted_value::EmittedValue;
use super::kept_binders::KeptBinders;
use super::lent_temporaries::LentTemporaries;
use super::lifted_value::LiftedValue;
use super::locals::LocalNames;
use super::plan::EmitPlan;
use crate::types::{TypedExpr, TypedProgram};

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
        self.lent_temporaries(|temporaries| temporaries.lift(value))
    }

    pub fn lift_kept_binders(self, value: &TypedExpr) -> LiftedValue<'_, TypedExpr> {
        self.lent_temporaries(|temporaries| temporaries.lift_kept_binders(value))
    }

    pub fn keep_a_binder_of(self, value: &TypedExpr) -> bool {
        KeptBinders::new(self.program, self.plan).any_in(value)
    }

    fn lent_temporaries<R>(self, lift: impl FnOnce(LentTemporaries<'p, '_>) -> R) -> R {
        let declared = self.locals.declared().clone();
        let mut names = |base: &str| self.locals.temporary(base);
        lift(LentTemporaries::new(self.program, self.plan, &mut names).after_declaring(declared))
    }
}
