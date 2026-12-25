use super::borrow_reach::{BorrowReach, ReachedPlaces};
use super::owner_rules::OwnerRules;
use super::path_step::PathStep;
use super::pattern_reach::PatternReach;
use super::sure_arm::SureArm;
use super::written_type_call::WrittenTypeCall;
use crate::ownership::CarriedType;
use crate::types::{
    TypedBinder, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedMatch,
    TypedPattern,
};

pub struct InnerBinding<'b, 'p> {
    rules: &'b OwnerRules<'p>,
    reach: BorrowReach<'b, 'p>,
    names: InnerNames<'b>,
}

enum InnerNames<'b> {
    Name(&'b TypedBinder),
    Pattern(&'b TypedPattern),
}

impl<'b, 'p> InnerBinding<'b, 'p> {
    pub fn of(
        rules: &'b OwnerRules<'p>,
        form: &'b TypedExpr,
        value: &'b TypedExpr,
    ) -> Option<Self> {
        BindingSearch { rules, form, value }.binding()
    }

    pub fn body(&self) -> &BorrowReach<'b, 'p> {
        &self.reach
    }

    pub fn places_of(&self, carried: CarriedType) -> ReachedPlaces {
        let names = match self.names {
            InnerNames::Name(binder) => vec![(binder, carried)],
            InnerNames::Pattern(pattern) => {
                PatternReach::new(self.rules.program()).binders(pattern, carried)
            }
        };
        self.reach.follow(names)
    }
}

#[derive(Clone, Copy)]
struct BindingSearch<'b, 'p> {
    rules: &'b OwnerRules<'p>,
    form: &'b TypedExpr,
    value: &'b TypedExpr,
}

impl<'b, 'p> BindingSearch<'b, 'p> {
    fn binding(self) -> Option<InnerBinding<'b, 'p>> {
        match &self.form.kind {
            TypedExprKind::Control(TypedControl::Match(matched))
                if std::ptr::eq(&*matched.value, self.value) =>
            {
                self.of_sure_arm(matched)
            }
            TypedExprKind::Control(_) => self.of_local(),
            TypedExprKind::Call(callee, _) => {
                self.of_parameter(TypedLambda::inlinable_literal(callee)?)
            }
            _ => None,
        }
    }

    fn of_sure_arm(self, matched: &'b TypedMatch) -> Option<InnerBinding<'b, 'p>> {
        let arm = SureArm::sole_of(matched, self.rules.program())?;
        Some(InnerBinding {
            rules: self.rules,
            reach: BorrowReach::of(self.rules, self.form, &arm.body),
            names: InnerNames::Pattern(&arm.pattern),
        })
    }

    fn of_local(self) -> Option<InnerBinding<'b, 'p>> {
        let block = PathStep::first_of(&[self.form, self.value]).block()?;
        let binder = block.items.iter().find_map(|item| match item {
            TypedBodyItem::Let(binder, bound) if std::ptr::eq(bound, self.value) => Some(binder),
            _ => None,
        })?;
        (!self.is_emitted_alone()).then(|| InnerBinding {
            rules: self.rules,
            reach: BorrowReach::of(self.rules, self.form, block),
            names: InnerNames::Name(binder),
        })
    }

    fn is_emitted_alone(self) -> bool {
        WrittenTypeCall::new(self.rules.program(), self.rules.plan())
            .with_fixed_type(self.form)
            .is_some()
    }

    fn of_parameter(self, lambda: &'b TypedLambda) -> Option<InnerBinding<'b, 'p>> {
        let (_, position) = PathStep::first_of(&[self.form, self.value]).passed_argument()?;
        Some(InnerBinding {
            rules: self.rules,
            reach: BorrowReach::of_called(self.rules, self.form, lambda),
            names: InnerNames::Name(lambda.params.get(position)?),
        })
    }
}
