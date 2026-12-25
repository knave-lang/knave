use rustc_hash::FxHashSet;

use super::argument_lenders::Lenders;
use super::function_uses::FunctionUses;
use super::region_rules::RegionRules;
use super::shrinking_types::ShrinkingTypes;
use crate::core::BindingId;
use crate::types::{OpaqueTypes, Type, TypedLambda};

pub(super) struct SharableLenders<'a, 'l> {
    rules: &'a dyn RegionRules,
    lambda: &'l TypedLambda,
    flows: FxHashSet<BindingId>,
}

impl<'a, 'l> SharableLenders<'a, 'l> {
    pub(super) fn of(
        rules: &'a dyn RegionRules,
        function: BindingId,
        lambda: &'l TypedLambda,
    ) -> Self {
        Self {
            rules,
            lambda,
            flows: rules.callee_visit(function).parameters.sharing(lambda),
        }
    }

    pub(super) fn restrict(&self, uses: &mut [FunctionUses]) {
        for function in uses {
            function.keep_lenders(|lenders| self.include(lenders));
        }
    }

    fn include(&self, lenders: &Lenders) -> bool {
        lenders.is_empty()
            || (lenders.is_disjoint(&self.flows)
                && !self.result_emits_as_impl()
                && self.all_shrink(lenders)
                && !self.any_belongs_to_a_value(lenders))
    }

    fn result_emits_as_impl(&self) -> bool {
        (self.lambda.body.tail()).is_some_and(|tail| self.emits_as_impl(&tail.ty))
    }

    fn emits_as_impl(&self, ty: &Type) -> bool {
        let rust_types = self.rules.program().declarations.types().rust_types();
        ty.holds_function() || OpaqueTypes::new(rust_types).occur_in(ty)
    }

    fn all_shrink(&self, lenders: &Lenders) -> bool {
        (self.lambda.params.iter())
            .filter(|param| lenders.contains(&param.binding))
            .all(|param| ShrinkingTypes::new(self.rules.program()).include(&param.ty))
    }

    fn any_belongs_to_a_value(&self, lenders: &Lenders) -> bool {
        (lenders.iter()).any(|lender| self.rules.is_parameter_of_a_value(*lender))
    }
}
