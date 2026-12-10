use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::types::assumed_collections::CollectionAssumption;
use crate::types::borrowed_items::ArgumentSite;
use crate::types::checker::TypeChecker;
use crate::types::forms::{
    ArgumentPassings, BorrowedItemsExplanations, CalleeParameterFacts, DeferredCallChecks,
    PastedTypes, ShallowResolution,
};
use crate::types::passing::ParameterCallRequest;
use crate::types::pasted_type::PastedType;
use crate::types::pinning::LiteralDefault;
use crate::types::ty::Type;
use crate::types::typed::{Borrow, PendingModeCheck, TypedExpr};

impl ArgumentPassings for TypeChecker {
    fn is_template_callee(&self, callee: &TypedExpr) -> bool {
        self.records.template_borrows.is_template(callee)
    }

    fn passes_as_written(&self, value: &TypedExpr) -> bool {
        self.passing_facts().passes_as_written(value)
    }

    fn pass_held_view(
        &mut self,
        callee: Option<&TypedExpr>,
        parameter: &Type,
        value: &TypedExpr,
    ) -> Option<Result<Borrow, Diagnostic>> {
        self.argument_passing()
            .pass_held_view(callee, parameter, value)
    }

    fn pass_to_parameter(
        &mut self,
        parameter: &Type,
        value: &TypedExpr,
    ) -> Result<Borrow, Diagnostic> {
        self.argument_passing().pass_argument(parameter, value)
    }
}

impl CalleeParameterFacts for TypeChecker {
    fn written_at(&self, function: BindingId, position: usize) -> bool {
        self.collected.checking_facts.written_at(function, position)
    }

    fn written_parameter_count(&self, function: BindingId) -> usize {
        (self.collected.checking_facts).written_parameter_count(function)
    }

    fn literal_default(&self, function: BindingId, position: usize) -> Option<&LiteralDefault> {
        self.literal_defaults.get(function, position)
    }

    fn assumed_collection(
        &self,
        function: BindingId,
        position: usize,
    ) -> Option<CollectionAssumption> {
        self.assumed_collections.get(function, position)
    }
}

impl DeferredCallChecks for TypeChecker {
    fn check_mode_later(&mut self, check: PendingModeCheck) {
        self.deferred.mode_checks.push(check);
    }

    fn label_parameter_call_later(&mut self, request: ParameterCallRequest) {
        self.deferred.label_requests.push(request);
    }
}

impl BorrowedItemsExplanations for TypeChecker {
    fn explain_borrowed_items(
        &self,
        site: &ArgumentSite<'_>,
        found: &Type,
        diagnostic: Diagnostic,
    ) -> Diagnostic {
        TypeChecker::explain_borrowed_items(self, site, found, diagnostic)
    }
}

impl PastedTypes for TypeChecker {
    fn pasted(&self, ty: &Type) -> PastedType {
        PastedType::of(&self.display(), ty)
    }
}

impl ShallowResolution for TypeChecker {
    fn shallow(&self, value: &Type) -> Type {
        self.unifier.shallow(value)
    }
}
