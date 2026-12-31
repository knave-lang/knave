use crate::core::BindingId;
use crate::ownership::subtree::Subtree;
use crate::ownership::whole_value_changes::WholeValueChanges;
use crate::types::{
    TypedArm, TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedMatch,
};

pub(super) struct ParameterMatches<'t> {
    parameter: BindingId,
    lambda: &'t TypedLambda,
}

impl<'t> ParameterMatches<'t> {
    pub(super) fn new(parameter: BindingId, lambda: &'t TypedLambda) -> Self {
        Self { parameter, lambda }
    }

    pub(super) fn bind_the_whole_value(&self) -> bool {
        self.arms().any(|arm| arm.pattern.name().is_some())
    }

    pub(super) fn replace_the_value_beside_its_parts(&self) -> bool {
        self.arms().any(|arm| {
            !arm.pattern.binders().is_empty()
                && WholeValueChanges::site_in_block(&arm.body, self.parameter).is_some()
        })
    }

    fn arms(&self) -> impl Iterator<Item = &'t TypedArm> {
        (self.lambda.body.expressions())
            .flat_map(Subtree::of)
            .filter_map(|expr| self.of_the_parameter(expr))
            .flat_map(|matched| &matched.arms)
    }

    fn of_the_parameter(&self, expr: &'t TypedExpr) -> Option<&'t TypedMatch> {
        let TypedExprKind::Control(TypedControl::Match(matched)) = &expr.kind else {
            return None;
        };
        let is_of_the_parameter = matches!(
            matched.value.kind,
            TypedExprKind::Leaf(TypedLeaf::Local(local)) if local == self.parameter
        );
        is_of_the_parameter.then_some(matched)
    }
}
