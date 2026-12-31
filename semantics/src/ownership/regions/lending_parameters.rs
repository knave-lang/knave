use rustc_hash::FxHashSet;

use super::body_flows::StoringBody;
use super::parameter_joins::ParameterJoins;
use super::region_rules::RegionRules;
use super::store_sites::StoreSites;
use super::storing_types::StoringTypes;
use crate::core::BindingId;
use crate::types::{PassedCall, TypedExpr, TypedLambda};

pub(super) struct LendingParameters<'r> {
    rules: &'r dyn RegionRules,
    storing: StoringTypes<'r>,
}

impl<'r> LendingParameters<'r> {
    pub(super) fn new(rules: &'r dyn RegionRules) -> Self {
        Self {
            rules,
            storing: StoringTypes::new(rules),
        }
    }

    pub(super) fn confirm(&self, closure: &TypedLambda, tied: &FxHashSet<BindingId>) -> bool {
        !(closure.body.expressions()).any(|expr| self.stores_in(expr))
            || self.of(closure).is_superset(tied)
    }

    fn stores_in(&self, expr: &TypedExpr) -> bool {
        PassedCall::of(expr).is_some_and(|call| self.is_store(&call))
            || (expr.children().into_iter()).any(|child| self.stores_in(child))
    }

    fn is_store(&self, call: &PassedCall) -> bool {
        (0..call.arguments.len()).any(|target| self.storing.may_receive_a_borrow(target, call))
    }

    fn of(&self, closure: &TypedLambda) -> FxHashSet<BindingId> {
        let sites = StoreSites::of(self.rules, closure);
        let mut lending = StoringBody::analysed(self.rules, closure).flows;
        lending.extend(ParameterJoins::of_stores(self.rules, closure, &sites).tied_values());
        lending
    }
}
