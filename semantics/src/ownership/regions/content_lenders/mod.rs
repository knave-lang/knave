mod lending_calls;
mod place_parts;
mod result_sources;

use rustc_hash::FxHashSet;

use lending_calls::{LendingCalls, PlaceLoan};
use place_parts::PlaceParts;

use super::region_rules::RegionRules;
use crate::core::BindingId;
use crate::types::{DefinitionTable, Type, TypedBinder, TypedLambda};

pub(super) struct ContentLenders<'a> {
    rules: &'a dyn RegionRules,
    calls: LendingCalls<'a>,
}

impl<'a> ContentLenders<'a> {
    pub(super) fn new(rules: &'a dyn RegionRules, definitions: &'a DefinitionTable<'a>) -> Self {
        Self {
            rules,
            calls: LendingCalls::new(rules, definitions),
        }
    }

    pub(super) fn among(
        &self,
        sharing_result: &FxHashSet<BindingId>,
        lambda: &TypedLambda,
    ) -> FxHashSet<BindingId> {
        (lambda.params.iter())
            .filter(|parameter| sharing_result.contains(&parameter.binding))
            .filter(|parameter| self.lends_only_its_content(lambda, parameter))
            .map(|parameter| parameter.binding)
            .collect()
    }

    fn lends_only_its_content(&self, lambda: &TypedLambda, parameter: &TypedBinder) -> bool {
        let mut visited = FxHashSet::default();
        let mut open = vec![(lambda, parameter)];
        while let Some((lambda, parameter)) = open.pop() {
            let Some(loans) = self.loans_of_place(lambda, parameter) else {
                return false;
            };
            for loan in loans {
                let PlaceLoan::PassedOn(callee, position) = loan else {
                    return false;
                };
                if visited.insert((callee, position)) {
                    open.extend(self.parameter_of(callee, position));
                }
            }
        }
        true
    }

    fn loans_of_place(
        &self,
        lambda: &TypedLambda,
        parameter: &TypedBinder,
    ) -> Option<Vec<PlaceLoan>> {
        let Type::Mut(_, place) = &parameter.ty else {
            return None;
        };
        let parts = PlaceParts::of(self.rules.program(), place)?;
        let result = &lambda.body.tail()?.ty;
        (!parts.may_be_borrowed_in(result)).then(|| self.calls.loans_in(lambda, &parts))
    }

    fn parameter_of(
        &self,
        function: BindingId,
        position: usize,
    ) -> Option<(&'a TypedLambda, &'a TypedBinder)> {
        let lambda = self.calls.function(function)?;
        Some((lambda, lambda.params.get(position)?))
    }
}

#[cfg(test)]
mod tests;
