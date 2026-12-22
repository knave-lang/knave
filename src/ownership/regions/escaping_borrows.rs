use super::body_flows::BodyFlows;
use super::capture_reach::CaptureReach;
use super::region_rules::RegionRules;
use crate::ownership::aliases::LetAliases;
use crate::types::{
    Parameterized, PassedCall, Regions, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLambda,
    TypedLeaf,
};

pub(super) struct EscapingBorrows<'r> {
    rules: &'r dyn RegionRules,
    aliases: &'r LetAliases<'r>,
    regions: &'r Regions,
    reach: &'r CaptureReach<'r>,
}

impl<'r> EscapingBorrows<'r> {
    pub(super) fn new(
        aliases: &'r LetAliases<'r>,
        regions: &'r Regions,
        reach: &'r CaptureReach<'r>,
    ) -> Self {
        Self {
            rules: reach.rules(),
            aliases,
            regions,
            reach,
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
                self.regions.tied(used.as_ref()).is_empty()
                    && !BodyFlows::of(self.rules, used, None).flows.is_empty()
            }
            _ => false,
        }
    }

    fn stores_outside(&self, call: &PassedCall, closure: &TypedLambda) -> bool {
        let is_store = |argument: &TypedArgument| self.is_outside_store(argument, closure);
        let carries_borrow = |argument: &TypedArgument| {
            !is_store(argument) && self.rules.carries_borrow(&argument.value.ty)
        };
        call.arguments.iter().any(is_store) && call.arguments.iter().any(carries_borrow)
    }

    fn is_outside_store(&self, argument: &TypedArgument, closure: &TypedLambda) -> bool {
        let Some(root) = argument.changed_root() else {
            return false;
        };
        let is_outside = self.reach.holds_a_capture(root)
            || closure.parameter_bindings().any(|param| param == root);
        is_outside
            && self
                .rules
                .carries_borrow(Self::changed_type(&argument.value.ty))
    }

    fn changed_type(ty: &Type) -> &Type {
        match ty {
            Type::Mut(_, changed) => changed,
            _ => ty,
        }
    }
}
