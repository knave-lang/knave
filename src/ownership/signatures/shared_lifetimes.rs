use super::method_lifetimes::MethodLifetimes;
use super::method_signature::MethodSignature;
use super::signature_borrows::SignatureBorrows;
use crate::types::{
    ParameterRole, Type, TypedDefinition, TypedExpr, TypedExprKind, TypedLambda, TypedProgram,
};

pub struct SharedLifetimes<'a> {
    program: &'a TypedProgram,
}

impl<'a> SharedLifetimes<'a> {
    pub fn new(program: &'a TypedProgram) -> Self {
        Self { program }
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
