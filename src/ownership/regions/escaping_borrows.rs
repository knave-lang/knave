use super::body_flows::BodyFlows;
use super::capture_reach::CaptureReach;
use super::lending_closures::LendingClosures;
use super::region_rules::RegionRules;
use super::storing_types::StoringTypes;
use super::untraced_stores::UntracedStores;
use crate::ownership::aliases::LetAliases;
use crate::types::{
    ChangedArgument, Parameterized, PassedCall, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
};

pub(super) struct EscapingBorrows<'r> {
    rules: &'r dyn RegionRules,
    aliases: &'r LetAliases<'r>,
    lending: &'r LendingClosures,
    reach: &'r CaptureReach<'r>,
    storing: StoringTypes<'r>,
    untraced: UntracedStores<'r>,
}

impl<'r> EscapingBorrows<'r> {
    pub(super) fn new(
        aliases: &'r LetAliases<'r>,
        lending: &'r LendingClosures,
        reach: &'r CaptureReach<'r>,
    ) -> Self {
        Self {
            rules: reach.rules(),
            aliases,
            lending,
            reach,
            storing: StoringTypes::new(reach.rules()),
            untraced: UntracedStores::new(reach.rules()),
        }
    }

    pub(super) fn may_leave(&self, closure: &TypedLambda) -> bool {
        closure
            .body
            .expressions()
            .any(|expr| self.escapes_in(expr, closure))
    }

    fn escapes_in(&self, expr: &TypedExpr, closure: &TypedLambda) -> bool {
        self.uses_an_untied_closure(expr)
            || self.untraced.may_happen_in(expr)
            || self.names_a_local_store(expr, closure)
            || PassedCall::of(expr).is_some_and(|call| self.stores_outside(&call, closure))
            || expr
                .children()
                .into_iter()
                .any(|child| self.escapes_in(child, closure))
    }

    fn uses_an_untied_closure(&self, expr: &TypedExpr) -> bool {
        if !matches!(expr.kind, TypedExprKind::Leaf(TypedLeaf::Local(_))) {
            return false;
        }
        match &self.aliases.resolve(expr).kind {
            TypedExprKind::Fn(used) => {
                !self.lending.may_tie(used.as_ref())
                    && !BodyFlows::of(self.rules, used, None).flows.is_empty()
            }
            _ => false,
        }
    }

    fn names_a_local_store(&self, expr: &TypedExpr, closure: &TypedLambda) -> bool {
        let TypedExprKind::Leaf(TypedLeaf::Local(local)) = expr.kind else {
            return false;
        };
        let is_parameter = closure.parameter_bindings().any(|param| param == local);
        !is_parameter && !self.reach.is_captured(local) && self.storing.include(&expr.ty)
    }

    fn stores_outside(&self, call: &PassedCall, closure: &TypedLambda) -> bool {
        call.arguments.iter().enumerate().any(|(target, argument)| {
            self.storing.may_receive_a_borrow(target, call)
                && ChangedArgument::of(argument)
                    .is_some_and(|changed| self.is_outside(&changed, closure))
        })
    }

    fn is_outside(&self, changed: &ChangedArgument, closure: &TypedLambda) -> bool {
        changed.root().is_none_or(|root| {
            self.reach.holds_a_capture(root)
                || closure.parameter_bindings().any(|param| param == root)
        })
    }
}
