use rustc_hash::FxHashSet;

use super::method_signature::MethodSignature;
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

    pub fn ties_function_result(&self, definition: &TypedDefinition, lambda: &TypedLambda) -> bool {
        self.is_named_by_function(definition, lambda)
            || self.can_lend_to_result(self.lending_parameters(definition, lambda))
    }

    pub fn ties_method_result(
        &self,
        method: &MethodSignature<'_>,
        lifetimes: &MethodLifetimes,
    ) -> bool {
        self.can_lend_to_result(method.ty.parameters().unwrap_or_default())
            || self.is_named_by_method(method, lifetimes)
    }

    pub fn is_named_by_function(&self, definition: &TypedDefinition, lambda: &TypedLambda) -> bool {
        self.stores_or_reassigns_a_borrow(lambda)
            || self.is_named_by_signature(&definition.value.ty, &definition.value)
    }

    pub fn is_named_by_method(
        &self,
        method: &MethodSignature<'_>,
        lifetimes: &MethodLifetimes,
    ) -> bool {
        lifetimes.shares_lifetime()
            || (method.receiver.is_none()
                && self.is_named_by_signature(method.ty, &method.definition.value))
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

    fn lending_parameters<'t>(
        &self,
        definition: &'t TypedDefinition,
        lambda: &TypedLambda,
    ) -> impl Iterator<Item = &'t Type> {
        let parameters = definition.value.ty.parameters().unwrap_or_default();
        ResultRegions::of(&self.program.ownership.regions, lambda)
            .lending_positions()
            .into_iter()
            .filter_map(|position| parameters.get(position))
    }

    fn can_lend_to_result<'t>(&self, parameters: impl IntoIterator<Item = &'t Type>) -> bool {
        parameters
            .into_iter()
            .any(|parameter| self.program.type_holds_borrow(parameter))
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
        !regions
            .stored(lambda)
            .with_values(regions.of(ParameterRole::Reassigned, lambda))
            .is_empty()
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
