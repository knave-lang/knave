use rustc_hash::{FxHashMap, FxHashSet};

use super::body_flows::BodyFlows;
use super::lambda_flows::FunctionFlows;
use super::nested_aliases::NestedAliases;
use super::region_rules::RegionRules;
use super::store_sites::StoreSite;
use super::storing_types::StoringTypes;
use crate::core::BindingId;
use crate::types::{
    StoredFlows, TailCalls, Type, TypedArgument, TypedBinder, TypedExpr, TypedLambda,
};

pub(super) struct ParameterJoins<'r> {
    rules: &'r dyn RegionRules,
    body: BodyFlows<'r>,
}

impl<'r> ParameterJoins<'r> {
    pub(super) fn of_function(
        rules: &'r dyn RegionRules,
        lambda: &TypedLambda,
        calls: &TailCalls,
    ) -> FunctionFlows {
        let mut body = BodyFlows::new(rules, lambda, None);
        let flows = body.block(&lambda.body);
        let flows = body.separating_higher_ranked(flows, lambda);
        let mut joins = Self { rules, body };
        FunctionFlows {
            flows,
            reassigned_parameters: joins.joined_by_tail_calls(lambda, calls),
        }
    }

    pub(super) fn of_stores(
        rules: &'r dyn RegionRules,
        lambda: &TypedLambda,
        sites: &[StoreSite],
    ) -> StoredFlows {
        let mut body = BodyFlows::new(rules, lambda, None);
        NestedAliases::collected_by(&mut body).block(&lambda.body);
        let mut joins = Self { rules, body };
        let mut stored = StoredFlows::default();
        for site in sites {
            stored.extend(joins.joined_by_store(site));
        }
        stored
    }

    fn joined_by_tail_calls(
        &mut self,
        lambda: &TypedLambda,
        calls: &TailCalls,
    ) -> FxHashSet<BindingId> {
        calls
            .arguments()
            .iter()
            .flat_map(|arguments| self.joined_by_tail_call(lambda, arguments))
            .collect()
    }

    fn joined_by_tail_call(
        &mut self,
        lambda: &TypedLambda,
        arguments: &[TypedArgument],
    ) -> FxHashSet<BindingId> {
        lambda
            .params
            .iter()
            .zip(arguments)
            .flat_map(|(param, argument)| self.joined_by_reassignment(param, &argument.value))
            .collect()
    }

    fn joined_by_reassignment(
        &mut self,
        param: &TypedBinder,
        value: &TypedExpr,
    ) -> FxHashSet<BindingId> {
        if !self.rules.carries_borrow(&param.ty) || !self.rules.carries_borrow(&value.ty) {
            return FxHashSet::default();
        }
        let mut sources = self.body.bound(value);
        sources.remove(&param.binding);
        if !sources.is_empty() {
            sources.insert(param.binding);
        }
        sources
    }

    fn joined_by_store(&mut self, site: &StoreSite) -> StoredFlows {
        let sources = self.body.bound(site.value);
        if sources.is_empty() {
            return StoredFlows::default();
        }
        let (looked_up_keys, values) =
            (sources.into_iter()).partition(|source| site.looked_up_through == Some(*source));
        let targets = self.body.bound(site.target.expr());
        match site.target.expr().field_place() {
            Some(place) if !self.reaches_the_caller(place.root_type) => Self::kept_in_the_function(
                values,
                looked_up_keys,
                targets.contains(&place.root).then_some(place.root),
            ),
            _ => StoredFlows::new(
                values,
                looked_up_keys,
                (targets.into_iter())
                    .map(|target| (target, site.target.crossed_from(target)))
                    .collect(),
            ),
        }
    }

    fn reaches_the_caller(&self, changed: &Type) -> bool {
        StoringTypes::new(self.rules).include(changed)
    }

    fn kept_in_the_function(
        mut values: FxHashSet<BindingId>,
        looked_up_keys: FxHashSet<BindingId>,
        changed_parameter: Option<BindingId>,
    ) -> StoredFlows {
        values.extend(changed_parameter);
        StoredFlows::new(values, looked_up_keys, FxHashMap::default())
    }
}
