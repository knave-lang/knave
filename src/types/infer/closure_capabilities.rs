use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::types::checker::TypeChecker;
use crate::types::closure_result_views::ClosureResultViews;
use crate::types::forms::{ClosureResultViewing, CopyDemands, UnknownChecks};
use crate::types::ty::Type;
use crate::types::typed::TypedBlock;

impl CopyDemands for TypeChecker {
    fn demands_copy(&self, binding: BindingId) -> bool {
        self.inferred_copies.contains(binding)
    }
}

impl ClosureResultViewing for TypeChecker {
    fn view_closure_result(
        &mut self,
        body: TypedBlock,
        result: &Type,
        found: &Type,
    ) -> Result<TypedBlock, Diagnostic> {
        ClosureResultViews::new(self).view_closure_result(body, result, found)
    }
}

impl UnknownChecks for TypeChecker {
    fn is_unsolved(&self, value: &Type) -> bool {
        matches!(self.unifier.shallow(value), Type::Var(_))
    }
}
