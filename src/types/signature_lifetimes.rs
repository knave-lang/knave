use super::passing::ParameterRole;
use super::signature_borrows::SignatureBorrows;
use super::stored_flows::StoredFlows;
use super::ty::Type;
use super::typed::{TypedDefinition, TypedExpr, TypedExprKind, TypedProgram};

pub struct SignatureLifetimes<'p> {
    program: &'p TypedProgram,
}

impl<'p> SignatureLifetimes<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn function_shares_one(&self, definition: &TypedDefinition, stored: &StoredFlows) -> bool {
        !stored.is_empty() || self.signature_shares_one(&definition.value.ty, &definition.value)
    }

    pub fn signature_shares_one(&self, signature: &Type, value: &TypedExpr) -> bool {
        let Type::Function(_, parameters, result) = signature else {
            return false;
        };
        self.program
            .function_type_needs_shared_lifetime(parameters, result)
            || (self.program.borrow_lifetimes(result) > 0 && self.result_flows_past_elision(value))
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
