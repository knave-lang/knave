use rustc_hash::FxHashSet;

use super::method_signature::MethodSignature;
use super::result_tie::ResultTie;
use super::signature_borrows::SignatureBorrows;
use crate::core::BindingId;
use crate::types::{
    MethodLifetimes, ParameterRole, ResultRegions, Type, TypedDefinition, TypedExpr, TypedExprKind,
    TypedLambda, TypedProgram,
};

pub struct SharedLifetimes<'a> {
    program: &'a TypedProgram,
}

impl<'a> SharedLifetimes<'a> {
    pub fn new(program: &'a TypedProgram) -> Self {
        Self { program }
    }

    pub fn result_tie_of_function(
        &self,
        definition: &TypedDefinition,
        lambda: &TypedLambda,
    ) -> ResultTie {
        let parameters = definition.value.ty.parameters().unwrap_or_default();
        self.result_tie_of_function_taking(parameters, definition, lambda)
    }

    pub fn result_tie_of_function_taking(
        &self,
        parameters: &[Type],
        definition: &TypedDefinition,
        lambda: &TypedLambda,
    ) -> ResultTie {
        if self.is_named_by_function(definition, lambda) {
            ResultTie::NamedLifetime
        } else {
            self.tie_to_lenders(self.lending_parameters(parameters, lambda))
        }
    }

    pub fn result_tie_of_method(
        &self,
        method: &MethodSignature<'_>,
        lifetimes: &MethodLifetimes,
    ) -> ResultTie {
        let parameters = method.ty.parameters().unwrap_or_default();
        self.result_tie_of_method_taking(parameters, method, lifetimes)
    }

    pub fn result_tie_of_method_taking(
        &self,
        parameters: &[Type],
        method: &MethodSignature<'_>,
        lifetimes: &MethodLifetimes,
    ) -> ResultTie {
        if self.is_named_by_method(method, lifetimes) {
            ResultTie::NamedLifetime
        } else {
            self.tie_to_lenders(parameters)
        }
    }

    pub fn is_named_by_function(&self, definition: &TypedDefinition, lambda: &TypedLambda) -> bool {
        self.stores_or_reassigns_a_borrow(lambda)
            || self.is_named_by_signature(&definition.value.ty, &definition.value)
    }

    pub fn parameters_of_method(
        &self,
        lambda: &TypedLambda,
        lifetimes: &MethodLifetimes,
    ) -> FxHashSet<BindingId> {
        if !lifetimes.shares_lifetime() {
            return self
                .program
                .ownership
                .regions
                .of(ParameterRole::FlowsToResult, lambda);
        }
        lambda
            .params
            .iter()
            .enumerate()
            .filter(|(position, _)| lifetimes.takes_shared_lifetime(*position))
            .map(|(_, param)| param.binding)
            .collect()
    }

    fn is_named_by_method(
        &self,
        method: &MethodSignature<'_>,
        lifetimes: &MethodLifetimes,
    ) -> bool {
        lifetimes.shares_lifetime()
            || (method.receiver.is_none()
                && self.is_named_by_signature(method.ty, &method.definition.value))
    }

    fn lending_parameters<'t>(
        &self,
        parameters: &'t [Type],
        lambda: &TypedLambda,
    ) -> impl Iterator<Item = &'t Type> {
        ResultRegions::of(&self.program.ownership.regions, lambda)
            .lending_positions()
            .into_iter()
            .filter_map(|position| parameters.get(position))
    }

    fn tie_to_lenders<'t>(&self, parameters: impl IntoIterator<Item = &'t Type>) -> ResultTie {
        let can_lend =
            (parameters.into_iter()).any(|parameter| self.program.type_holds_borrow(parameter));
        if can_lend {
            ResultTie::LentParameter
        } else {
            ResultTie::Untied
        }
    }

    fn is_named_by_signature(&self, signature: &Type, value: &TypedExpr) -> bool {
        let Type::Function(_, parameters, result) = signature else {
            return false;
        };
        self.program
            .function_type_needs_shared_lifetime(parameters, result)
            || (self.program.borrow_lifetimes(result) > 0 && self.result_flows_past_elision(value))
    }

    fn stores_or_reassigns_a_borrow(&self, lambda: &TypedLambda) -> bool {
        let regions = &self.program.ownership.regions;
        [
            ParameterRole::StoredValue,
            ParameterRole::LookedUpKey,
            ParameterRole::Reassigned,
        ]
        .into_iter()
        .any(|role| !regions.of(role, lambda).is_empty())
    }

    fn result_flows_past_elision(&self, value: &TypedExpr) -> bool {
        let TypedExprKind::Fn(lambda) = &value.kind else {
            return false;
        };
        let flowing = self
            .program
            .ownership
            .regions
            .of(ParameterRole::FlowsToResult, lambda.as_ref());
        lambda.params.iter().any(|param| {
            flowing.contains(&param.binding)
                && SignatureBorrows::new(self.program).hides_borrow_from_elision(&param.ty)
        })
    }
}
