use super::own_statement::OwnStatement;
use super::update_block::UpdateBlock;
use crate::emit::borrow_reach::{BorrowReach, ReachedPlaces};
use crate::emit::carried_step::{CarriedStep, PlaceUse};
use crate::emit::closure_search::ClosureSearch;
use crate::emit::held_locals::{HeldBorrow, HeldLocals};
use crate::emit::owner_rules::OwnerRules;
use crate::emit::path_step::PathStep;
use crate::emit::pattern_reach::PatternReach;
use crate::emit::template_call_layouts::TemplateCallLayouts;
use crate::emit::written_type_call::WrittenTypeCall;
use crate::ownership::CarriedType;
use crate::types::{PassedCall, TypedArm, TypedControl, TypedExpr, TypedExprKind, TypedMatch};

pub enum BorrowStep {
    InPlace(ReachedPlaces),
    Escapes(ReachedPlaces),
}

impl BorrowStep {
    pub fn along(
        rules: &OwnerRules<'_>,
        path_to_the_item: &[&TypedExpr],
        borrow: HeldBorrow<'_>,
    ) -> Self {
        let (outer_forms, step) = path_to_the_item.split_at(path_to_the_item.len() - 2);
        let (form, item) = (step[0], step[1]);
        let search = StepSearch {
            rules,
            held: borrow.held,
            form,
            item,
            place_use: PlaceUse::within(outer_forms),
        };
        search.step(borrow.carried)
    }
}

#[derive(Clone, Copy)]
struct StepSearch<'r, 'p> {
    rules: &'r OwnerRules<'p>,
    held: &'r HeldLocals,
    form: &'r TypedExpr,
    item: &'r TypedExpr,
    place_use: PlaceUse,
}

impl StepSearch<'_, '_> {
    fn step(self, carried: CarriedType) -> BorrowStep {
        match &self.form.kind {
            _ if UpdateBlock::is_written_for(self.form) => {
                BorrowStep::Escapes(self.passed_on(carried))
            }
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
            TypedExprKind::Control(_)
                if !WrittenTypeCall::of_rules(self.rules).emits_alone(self.form) =>
            {
                BorrowStep::Escapes(self.passed_on(carried))
            }
            TypedExprKind::Fn(_) => BorrowStep::Escapes(self.passed_on(carried)),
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
        OwnStatement::new(self.rules).holds_argument(self.form, self.item)
            || self.template_reads_past_a_statement(result)
    }

    fn template_reads_past_a_statement(self, result: &ReachedPlaces) -> bool {
        let layout = TemplateCallLayouts::new(self.rules.plan()).layout_of(self.form);
        PathStep::first_of(&[self.form, self.item])
            .passed_argument()
            .is_some_and(|(_, position)| {
                layout.names_argument(position)
                    || !result.value.is_free() && layout.encloses_argument(position)
            })
    }

    fn passed_on(self, carried: CarriedType) -> ReachedPlaces {
        let closures = ClosureSearch::new(self.rules);
        let step = CarriedStep::new(closures.functions().beside(self.held), self.place_use);
        ReachedPlaces::of_value(step.into_parent(self.form, self.item, carried))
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
