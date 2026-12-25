use super::borrow_reach::{BorrowReach, ReachedPlaces};
use super::carried_step::CarriedStep;
use super::owner_rules::OwnerRules;
use super::path_step::PathStep;
use super::pattern_reach::PatternReach;
use super::template_call_layouts::TemplateCallLayouts;
use super::written_type_call::WrittenTypeCall;
use crate::ownership::CarriedType;
use crate::types::{PassedCall, TypedArm, TypedControl, TypedExpr, TypedExprKind, TypedMatch};

pub enum BorrowStep {
    InPlace(ReachedPlaces),
    Escapes(ReachedPlaces),
}

impl BorrowStep {
    pub fn along(rules: &OwnerRules<'_>, path: &[&TypedExpr], carried: CarriedType) -> Self {
        let (form, item) = (path[0], path[1]);
        StepSearch { rules, form, item }.step(carried)
    }
}

#[derive(Clone, Copy)]
struct StepSearch<'r, 'p> {
    rules: &'r OwnerRules<'p>,
    form: &'r TypedExpr,
    item: &'r TypedExpr,
}

impl StepSearch<'_, '_> {
    fn step(self, carried: CarriedType) -> BorrowStep {
        match &self.form.kind {
            _ if PassedCall::of(self.form).is_some() => self.call_step(carried),
            TypedExprKind::Control(TypedControl::If(test, ..))
                if std::ptr::eq(&**test, self.item) =>
            {
                BorrowStep::InPlace(ReachedPlaces::default())
            }
            TypedExprKind::Control(TypedControl::Match(matched))
                if std::ptr::eq(&*matched.value, self.item) =>
            {
                BorrowStep::InPlace(self.places_in_the_arms(matched, carried))
            }
            TypedExprKind::Control(_) if !self.is_emitted_alone() => {
                BorrowStep::Escapes(self.passed_on(carried))
            }
            _ => BorrowStep::InPlace(self.passed_on(carried)),
        }
    }

    fn call_step(self, carried: CarriedType) -> BorrowStep {
        let result = self.passed_on(carried);
        if self.lends_past_the_call(&result) {
            BorrowStep::Escapes(result)
        } else {
            BorrowStep::InPlace(result)
        }
    }

    fn lends_past_the_call(self, result: &ReachedPlaces) -> bool {
        let layout = TemplateCallLayouts::new(self.rules.plan()).layout_of(self.form);
        PathStep::first_of(&[self.form, self.item])
            .passed_argument()
            .is_some_and(|(_, position)| {
                layout.binds_arguments()
                    || !result.value.is_free() && layout.encloses_argument(position)
            })
    }

    fn passed_on(self, carried: CarriedType) -> ReachedPlaces {
        let step = CarriedStep::new(self.rules);
        ReachedPlaces::of_value(step.into_parent(self.form, self.item, carried))
    }

    fn is_emitted_alone(self) -> bool {
        WrittenTypeCall::new(self.rules.program(), self.rules.plan())
            .with_fixed_type(self.form)
            .is_some()
    }

    fn places_in_the_arms(self, matched: &TypedMatch, carried: CarriedType) -> ReachedPlaces {
        (matched.arms.iter())
            .map(|arm| self.places_in_the_arm(arm, carried.clone()))
            .fold(ReachedPlaces::default(), ReachedPlaces::merged)
    }

    fn places_in_the_arm(self, arm: &TypedArm, carried: CarriedType) -> ReachedPlaces {
        let names = PatternReach::new(self.rules.program()).binders(&arm.pattern, carried);
        BorrowReach::of(self.rules, self.form, &arm.body).follow(names)
    }
}
