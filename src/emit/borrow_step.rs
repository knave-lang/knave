use super::borrow_reach::BorrowReach;
use super::bound_names::BoundNames;
use super::carried_step::CarriedStep;
use super::owner_rules::OwnerRules;
use super::path_step::PathStep;
use super::pattern_reach::PatternReach;
use super::sure_arm::SureArm;
use super::template_call_layouts::TemplateCallLayouts;
use super::written_type_call::WrittenTypeCall;
use crate::ownership::CarriedType;
use crate::types::{
    PassedCall, TypedArm, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind,
    TypedLambda, TypedMatch,
};

pub enum BorrowStep {
    Ends,
    Carries(CarriedType),
    Escapes,
}

impl BorrowStep {
    pub fn along(rules: &OwnerRules<'_>, path: &[&TypedExpr], carried: CarriedType) -> Self {
        StepSearch { rules }.step(path, carried)
    }

    fn carrying(carried: CarriedType) -> Self {
        if carried.is_free() {
            Self::Ends
        } else {
            Self::Carries(carried)
        }
    }

    fn or(self, other: Self) -> Self {
        match (self, other) {
            (Self::Escapes, _) | (_, Self::Escapes) => Self::Escapes,
            (Self::Ends, step) | (step, Self::Ends) => step,
            (Self::Carries(one), Self::Carries(other)) => Self::Carries(one.merged(other)),
        }
    }
}

#[derive(Clone, Copy)]
struct StepSearch<'r, 'p> {
    rules: &'r OwnerRules<'p>,
}

impl StepSearch<'_, '_> {
    fn step(self, path: &[&TypedExpr], carried: CarriedType) -> BorrowStep {
        let (parent, child) = (path[0], path[1]);
        match &parent.kind {
            _ if PassedCall::of(parent).is_some() => self.call_step(parent, child, carried),
            TypedExprKind::Control(TypedControl::If(test, ..)) => Self::if_step(test, child),
            TypedExprKind::Control(TypedControl::Block(block))
                if !self.is_emitted_alone(parent) =>
            {
                self.block_step(block, child, carried)
            }
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                self.match_step(matched, path, carried)
            }
            _ => self.carried_step(parent, child, carried),
        }
    }

    fn carried_step(
        self,
        parent: &TypedExpr,
        child: &TypedExpr,
        carried: CarriedType,
    ) -> BorrowStep {
        BorrowStep::carrying(CarriedStep::new(self.rules).into_parent(parent, child, carried))
    }

    fn if_step(test: &TypedExpr, child: &TypedExpr) -> BorrowStep {
        if std::ptr::eq(test, child) {
            BorrowStep::Ends
        } else {
            BorrowStep::Escapes
        }
    }

    fn is_emitted_alone(self, block: &TypedExpr) -> bool {
        WrittenTypeCall::new(self.rules.program(), self.rules.plan())
            .with_fixed_type(block)
            .is_some()
    }

    fn call_step(self, parent: &TypedExpr, child: &TypedExpr, carried: CarriedType) -> BorrowStep {
        let Some((call, position)) = PathStep::first_of(&[parent, child]).passed_argument() else {
            return self.carried_step(parent, child, carried);
        };
        let layout = TemplateCallLayouts::new(self.rules.plan()).layout_of(parent);
        if layout.binds_arguments() {
            return BorrowStep::Escapes;
        }
        if let Some(lambda) = TypedLambda::inlinable_literal(call.callee) {
            let names =
                (lambda.params.get(position)).map_or(BoundNames::Unbound, BoundNames::Parameter);
            return self.inner_form_step(names, carried);
        }
        match self.carried_step(parent, child, carried) {
            BorrowStep::Carries(_) if layout.encloses_argument(position) => BorrowStep::Escapes,
            step => step,
        }
    }

    fn inner_form_step(self, names: BoundNames<'_, '_>, carried: CarriedType) -> BorrowStep {
        if names.end_their_borrows(self.rules, carried) {
            BorrowStep::Ends
        } else {
            BorrowStep::Escapes
        }
    }

    fn block_step(self, block: &TypedBlock, child: &TypedExpr, carried: CarriedType) -> BorrowStep {
        let bound = block.items.iter().find_map(|item| match item {
            TypedBodyItem::Let(binder, value) if std::ptr::eq(value, child) => Some(binder),
            _ => None,
        });
        let Some(binder) = bound else {
            return BorrowStep::Escapes;
        };
        let reach = BorrowReach::of(self.rules, block);
        self.inner_form_step(BoundNames::InBlock(binder, &reach), carried)
    }

    fn match_step(
        self,
        matched: &TypedMatch,
        path: &[&TypedExpr],
        carried: CarriedType,
    ) -> BorrowStep {
        let value = path[1];
        if !std::ptr::eq(&*matched.value, value) {
            let body = PathStep::first_of(path).block();
            return body.map_or(BorrowStep::Escapes, |body| {
                self.block_step(body, value, carried)
            });
        }
        match SureArm::sole_of(matched, self.rules.program()) {
            Some(arm) => self.inner_form_step(BoundNames::Pattern(&arm.pattern), carried),
            None => (matched.arms.iter())
                .map(|arm| self.held_arm_step(arm, carried.clone()))
                .fold(BorrowStep::Ends, BorrowStep::or),
        }
    }

    fn held_arm_step(self, arm: &TypedArm, carried: CarriedType) -> BorrowStep {
        let names = PatternReach::new(self.rules.program()).binders(&arm.pattern, carried);
        let starts = names.into_iter().map(|(name, part)| (name.binding, part));
        let places = BorrowReach::of(self.rules, &arm.body).follow(starts.collect());
        if places.is_stored_outside {
            BorrowStep::Escapes
        } else {
            BorrowStep::carrying(places.value)
        }
    }
}
