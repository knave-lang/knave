use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::types::checker::TypeChecker;
use crate::types::copy::copying_use::CopyingUse;
use crate::types::forms::{ClosureResultViewing, CopyDemands};
use crate::types::string_view_calls::StringViewCalls;
use crate::types::ty::Type;
use crate::types::typed::TypedBlock;

impl CopyDemands for TypeChecker {
    fn copying_use(&self, binding: BindingId) -> Option<CopyingUse> {
        self.collected.literals.copying_use(binding)
    }
}

impl ClosureResultViewing for TypeChecker {
    fn view_closure_result(
        &mut self,
        body: TypedBlock,
        result: &Type,
        found: &Type,
    ) -> Result<TypedBlock, Diagnostic> {
        StringViewCalls::new(self).view_closure_result(body, result, found)
    }
}
