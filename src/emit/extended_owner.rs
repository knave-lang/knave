use super::called_templates::CalledTemplates;
use super::owner_rules::OwnerRules;
use super::path_step::PathStep;
use crate::types::{Borrow, RustType, TypedExpr, TypedExprKind, TypedStructExpr};

#[derive(Clone, Copy)]
pub struct ExtendedOwner<'r, 'p> {
    rules: &'r OwnerRules<'p>,
}

impl<'r, 'p> ExtendedOwner<'r, 'p> {
    pub fn new(rules: &'r OwnerRules<'p>) -> Self {
        Self { rules }
    }

    pub fn ends(self, path: &[&TypedExpr]) -> bool {
        let [values @ .., _] = path else {
            return false;
        };
        let lends_a_field = matches!(
            values.last().map(|value| &value.kind),
            Some(TypedExprKind::Struct(TypedStructExpr::Field(..)))
        );
        lends_a_field && values.windows(2).all(|step| self.extends(step))
    }

    fn extends(self, step: &[&TypedExpr]) -> bool {
        match &step[0].kind {
            TypedExprKind::Variant(..) | TypedExprKind::Struct(TypedStructExpr::New(..)) => true,
            _ => self.builds_a_pair(PathStep::first_of(step)),
        }
    }

    fn builds_a_pair(self, step: PathStep<'_>) -> bool {
        let templates = CalledTemplates::new(self.rules.program(), self.rules.plan());
        step.passed_argument().is_some_and(|(call, position)| {
            call.arguments[position].borrow == Borrow::None
                && (templates.of(call.callee))
                    .is_some_and(|template| *template.template == *RustType::PAIR_TEMPLATE)
        })
    }
}
