use rustc_hash::FxHashSet;

use super::body_flows::BodyFlows;
use super::capture_reach::CaptureReach;
use super::escaping_borrows::EscapingBorrows;
use super::kept_borrow_rules::KeptBorrowRules;
use super::region_rules::RegionRules;
use super::result_held_parameters::ResultHeldParameters;
use crate::core::BindingId;
use crate::ownership::aliases::LetAliases;
use crate::types::{
    GenericId, MentionedGenerics, OpaqueTypes, Regions, Type, TypeLifetimes, TypedExpr, TypedLambda,
};

pub(super) struct ClosureTies<'a> {
    rules: &'a dyn RegionRules,
    held: &'a ResultHeldParameters<'a>,
    aliases: &'a LetAliases<'a>,
}

impl<'a> ClosureTies<'a> {
    pub(super) fn new(
        rules: &'a dyn RegionRules,
        held: &'a ResultHeldParameters<'a>,
        aliases: &'a LetAliases<'a>,
    ) -> Self {
        Self {
            rules,
            held,
            aliases,
        }
    }

    pub(super) fn of(
        &self,
        closure: &TypedLambda,
        ty: &Type,
        regions: &Regions,
    ) -> FxHashSet<BindingId> {
        let Type::Function(_, parameters, result) = ty else {
            return FxHashSet::default();
        };
        if !self.can_write_signature(parameters, result) {
            return FxHashSet::default();
        }
        let rules = KeptBorrowRules::new(self.rules);
        let captures = CaptureReach::of(&rules, self.aliases, closure);
        if EscapingBorrows::new(self.aliases, regions, &captures).may_leave(closure) {
            return FxHashSet::default();
        }
        if self.opaque_types().is_opaque(result) {
            self.of_opaque_result(closure, ty, &captures)
        } else {
            self.of_named_result(closure, &captures)
        }
    }

    fn can_write_signature(&self, parameters: &[Type], result: &Type) -> bool {
        let parts = || parameters.iter().chain(std::iter::once(result));
        !matches!(result, Type::Function(..))
            && !parts().any(Type::has_vars)
            && !parts().any(|part| TypeLifetimes::of(part).names_written())
            && !parameters
                .iter()
                .chain(self.named_parts(result))
                .any(|part| self.opaque_types().appear_in(part))
    }

    fn named_parts<'t>(&self, result: &'t Type) -> Vec<&'t Type> {
        if self.opaque_types().is_opaque(result) {
            result.parts()
        } else {
            vec![result]
        }
    }

    fn of_named_result(
        &self,
        closure: &TypedLambda,
        captures: &CaptureReach,
    ) -> FxHashSet<BindingId> {
        if captures.result_may_borrow_a_capture(closure) {
            return FxHashSet::default();
        }
        BodyFlows::of(self.rules, closure, None).flows
    }

    fn of_opaque_result(
        &self,
        closure: &TypedLambda,
        ty: &Type,
        captures: &CaptureReach,
    ) -> FxHashSet<BindingId> {
        let rules = captures.rules();
        if !captures.captures_nothing(closure) || !self.can_infer_generics(closure, ty) {
            return FxHashSet::default();
        }
        let borrowing = self.borrowing_parameters(closure);
        let mut lending = BodyFlows::of(rules, closure, None).flows;
        lending.extend(self.held.of(closure));
        if lending.is_disjoint(&borrowing) {
            return FxHashSet::default();
        }
        borrowing
    }

    fn can_infer_generics(&self, closure: &TypedLambda, ty: &Type) -> bool {
        let inferred = MentionedGenerics::of(ty);
        let is_inferred = |generic: &GenericId| {
            inferred.contains(generic) && self.rules.program().generics.contains_key(generic)
        };
        closure
            .body
            .expressions()
            .all(|expr| Self::mentions_only(expr, &is_inferred))
    }

    fn mentions_only(expr: &TypedExpr, is_inferred: &impl Fn(&GenericId) -> bool) -> bool {
        MentionedGenerics::of(&expr.ty).iter().all(is_inferred)
            && expr
                .children()
                .into_iter()
                .all(|child| Self::mentions_only(child, is_inferred))
    }

    fn borrowing_parameters(&self, closure: &TypedLambda) -> FxHashSet<BindingId> {
        closure
            .params
            .iter()
            .filter(|param| self.rules.carries_borrow(&param.ty))
            .map(|param| param.binding)
            .collect()
    }

    fn opaque_types(&self) -> OpaqueTypes<'_> {
        OpaqueTypes::new(self.rules.program().declarations.types().rust_types())
    }
}
