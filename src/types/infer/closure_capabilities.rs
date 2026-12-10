use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::types::checker::TypeChecker;
use crate::types::forms::{ClosureResultViews, CopyDemands, FunctionFrames, UnknownChecks};
use crate::types::function_frame::FunctionFrame;
use crate::types::ty::Type;
use crate::types::typed::TypedBlock;

impl FunctionFrames for TypeChecker {
    fn within_frame<T>(&mut self, frame: FunctionFrame, body: impl FnOnce(&mut Self) -> T) -> T {
        let enclosing = self.scope.enter_frame(frame);
        let result = body(self);
        self.scope.restore_frame(enclosing);
        result
    }
}

impl CopyDemands for TypeChecker {
    fn demands_copy(&self, binding: BindingId) -> bool {
        self.inferred_copies.contains(binding)
    }
}

impl ClosureResultViews for TypeChecker {
    fn view_closure_result(
        &mut self,
        body: TypedBlock,
        result: &Type,
        found: &Type,
    ) -> Result<TypedBlock, Diagnostic> {
        TypeChecker::view_closure_result(self, body, result, found)
    }
}

impl UnknownChecks for TypeChecker {
    fn is_unsolved(&self, value: &Type) -> bool {
        matches!(self.unifier.shallow(value), Type::Var(_))
    }
}
