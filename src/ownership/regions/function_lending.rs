use rustc_hash::FxHashSet;

use super::argument_lenders::Lenders;
use super::callee_parameters::CalleeParameters;
use super::function_uses::{FunctionUseSearch, FunctionUses};
use super::open_functions::OpenFunctions;
use super::region_rules::RegionRules;
use crate::core::BindingId;
use crate::types::TypedLambda;

#[derive(Default)]
pub struct FunctionLending {
    pub sharing: FxHashSet<BindingId>,
    pub eliding: FxHashSet<BindingId>,
}

impl FunctionLending {
    fn record(&mut self, function: BindingId, lenders: Option<Lenders>) {
        match lenders {
            Some(lenders) => {
                self.sharing.insert(function);
                self.sharing.extend(lenders);
            }
            None => {
                self.eliding.insert(function);
            }
        }
    }
}

pub(super) struct LendingSearch<'a, 'l> {
    rules: &'a dyn RegionRules,
    open: OpenFunctions<'a>,
    lambda: &'l TypedLambda,
    flows: &'l FxHashSet<BindingId>,
}

impl<'a, 'l> LendingSearch<'a, 'l> {
    pub(super) fn new(
        rules: &'a dyn RegionRules,
        lambda: &'l TypedLambda,
        flows: &'l FxHashSet<BindingId>,
    ) -> Self {
        Self {
            rules,
            open: OpenFunctions::new(rules.program()),
            lambda,
            flows,
        }
    }

    pub(super) fn lending(
        &self,
        mut callee_parameters: impl FnMut(BindingId) -> CalleeParameters,
    ) -> FunctionLending {
        let mut lending = FunctionLending::default();
        for uses in self.uses() {
            let elided = (uses.passes.iter())
                .any(|passed| callee_parameters(passed.callee).elides(passed.position));
            let lenders = uses
                .lenders
                .filter(|lenders| !elided && self.can_share(lenders));
            lending.record(uses.function, lenders);
        }
        lending
    }

    fn uses(&self) -> Vec<FunctionUses> {
        let functions = self.open.parameters(self.lambda);
        if functions.is_empty() {
            return Vec::new();
        }
        FunctionUseSearch::of(self.rules.program(), self.lambda, &functions)
    }

    fn can_share(&self, lenders: &Lenders) -> bool {
        lenders.is_disjoint(self.flows)
            && self.open.can_share_a_lifetime(self.lambda, lenders)
            && !(lenders.iter()).any(|lender| self.rules.is_parameter_of_a_value(*lender))
    }
}
