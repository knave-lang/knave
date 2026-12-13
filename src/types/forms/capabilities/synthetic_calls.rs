use super::ArgumentListTyping;
use crate::diagnostic::Diagnostic;
use crate::types::forms::SyntheticCall;
use crate::types::typed::TypedExpr;

pub(in crate::types) trait SyntheticCalls {
    fn type_synthetic_call(&mut self, call: SyntheticCall<'_>) -> Result<TypedExpr, Diagnostic>;
}

impl<C: ArgumentListTyping> SyntheticCalls for C {
    fn type_synthetic_call(&mut self, call: SyntheticCall<'_>) -> Result<TypedExpr, Diagnostic> {
        call.type_with(self)
    }
}
