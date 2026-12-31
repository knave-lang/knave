use std::borrow::Cow;

use super::emitted_value::EmittedValue;
use super::kept_binder::KeptBinder;
use super::lift_placement::LiftPlacement;
use super::lifted_temporaries::LiftedTemporaries;
use super::lifted_temporary::LiftedTemporary;
use super::lifted_value::LiftedValue;
use crate::types::TypedExpr;

pub struct LiftPlan {
    declarations: Vec<LiftedTemporary>,
    binders: Vec<KeptBinder>,
    lifts: Vec<Box<dyn LiftPlacement>>,
}

impl LiftPlan {
    pub const OWNER: &'static str = "owner";

    pub fn new(binders: Vec<KeptBinder>, lifts: Vec<Box<dyn LiftPlacement>>) -> Self {
        Self {
            declarations: Vec::new(),
            binders,
            lifts,
        }
    }

    pub fn after(self, declarations: Vec<LiftedTemporary>) -> Self {
        Self {
            declarations,
            ..self
        }
    }

    pub fn lift<'v, T: EmittedValue>(
        self,
        value: &'v T,
        names: &mut dyn FnMut(&str) -> String,
    ) -> LiftedValue<'v, T> {
        if self.lifts_nothing() {
            return LiftedValue::unlifted(value);
        }
        self.lift_from(value.expression().clone(), value, names)
    }

    pub fn lift_from<'v, T: EmittedValue>(
        self,
        mut expression: TypedExpr,
        value: &'v T,
        names: &mut dyn FnMut(&str) -> String,
    ) -> LiftedValue<'v, T> {
        let temporaries = self.take(&mut expression, names);
        LiftedValue::new(temporaries, Cow::Owned(value.with_expression(expression)))
    }

    fn lifts_nothing(&self) -> bool {
        self.declarations.is_empty() && self.binders.is_empty() && self.lifts.is_empty()
    }

    fn take(
        self,
        root: &mut TypedExpr,
        names: &mut dyn FnMut(&str) -> String,
    ) -> LiftedTemporaries {
        let mut temporaries = LiftedTemporaries::default();
        for declaration in self.declarations {
            temporaries.declare(declaration);
        }
        let mut binders = self.binders.into_iter().peekable();
        for lift in &self.lifts {
            let earlier = |binder: &KeptBinder| binder.is_bound_before(lift.position());
            while let Some(binder) = binders.next_if(earlier) {
                temporaries.declare_enclosed(binder.declared());
            }
            lift.place(lift.take(root, names(Self::OWNER)), &mut temporaries);
        }
        for binder in binders {
            temporaries.declare_enclosed(binder.declared());
        }
        temporaries
    }
}

#[cfg(test)]
mod tests {
    use super::LiftPlan;
    use crate::emit::lifted_temporary::LiftedTemporary;
    use crate::emit::test_program::TestProgram;

    struct PlanFixture;

    impl PlanFixture {
        fn lifted_after(declarations: Vec<LiftedTemporary>) -> usize {
            let program = TestProgram::new("(defn main () (local size 1) (println size))");
            LiftPlan::new(Vec::new(), Vec::new())
                .after(declarations)
                .lift(program.last_let_value("main"), &mut str::to_string)
                .temporaries()
                .len()
        }
    }

    #[test]
    fn lifts_nothing_without_a_lift_or_a_declaration() {
        assert_eq!(PlanFixture::lifted_after(Vec::new()), 0);
    }

    #[test]
    fn keeps_an_earlier_declaration_without_a_lift() {
        let declaration = LiftedTemporary::declared("owner".to_string());
        assert_eq!(PlanFixture::lifted_after(vec![declaration]), 1);
    }
}
