use crate::core::{AutoborrowedReceiver, BindingId, ParsedTemplate};
use crate::diagnostic::Diagnostic;
use crate::types::borrowed_items::ArgumentSite;
use crate::types::checker::TypeChecker;
use crate::types::collection_assumption::CollectionAssumption;
use crate::types::forms::{
    ArgumentPassings, BorrowedItemsExplanations, BorrowedStringViews, CalleeParameterFacts,
    CalleePassings, DeferredCallChecks, PastedTypes, ShallowResolution, SharedPassingRules,
    StringViewRules,
};
use crate::types::literal_defaults::LiteralDefault;
use crate::types::passing::{
    CalleePassing, ParameterCallRequest, SharedGroup, SharedMemberPassing, SharedVariableGroup,
};
use crate::types::pasted_type::PastedType;
use crate::types::string_view_calls::StringViewCalls;
use crate::types::string_views::StringViews;
use crate::types::template_ties::TemplateTies;
use crate::types::ty::Type;
use crate::types::type_paster::TypePaster;
use crate::types::typed::{Borrow, PendingModeCheck, TypedArgument, TypedExpr};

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

    fn pass_written_receiver(
        &mut self,
        site: &ArgumentSite<'_>,
        parameter: &Type,
        value: &TypedExpr,
    ) -> Option<Result<Borrow, Diagnostic>> {
        let callee = site.callee?;
        let autoborrowed = |parsed: &ParsedTemplate, _: Option<&TemplateTies>| {
            AutoborrowedReceiver::of(parsed).is(site.position)
        };
        if !self
            .records
            .template_borrows
            .read_template(callee, false, autoborrowed)
        {
            return None;
        }
        let other_parameters = site.other_parameters();
        self.argument_passing()
            .written_receiver()
            .pass(parameter, &other_parameters, value)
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
        (self.collected.checking_facts.written_parameters).written_at(function, position)
    }

    fn lent_to<'t>(&self, function: BindingId, lent: &'t Type) -> &'t Type {
        self.collected.copies.copied.lent_to(function, lent)
    }

    fn written_parameter_count(&self, function: BindingId) -> usize {
        (self.collected.checking_facts.written_parameters).written_parameter_count(function)
    }

    fn literal_default(&self, function: BindingId, position: usize) -> Option<&LiteralDefault> {
        self.collected
            .literals
            .literal_defaults()
            .get(function, position)
    }

    fn assumed_collection(
        &self,
        function: BindingId,
        position: usize,
    ) -> Option<CollectionAssumption> {
        self.collected
            .literals
            .assumed_collection(function, position)
    }
}

impl DeferredCallChecks for TypeChecker {
    fn check_mode_later(&mut self, check: PendingModeCheck) {
        self.deferred.mode_checks.push(check);
    }

    fn label_parameter_call_later(&mut self, request: ParameterCallRequest) {
        let callee = self.collected.copies.copied.reader_of(request.callee);
        (self.deferred.label_requests).push(ParameterCallRequest { callee, ..request });
    }
}

impl BorrowedItemsExplanations for TypeChecker {
    fn explain_borrowed_items(
        &self,
        site: &ArgumentSite<'_>,
        found: &Type,
        diagnostic: Diagnostic,
    ) -> Diagnostic {
        self.borrowing_help().explain(site, found, diagnostic)
    }
}

impl PastedTypes for TypeChecker {
    fn pasted(&self, ty: &Type) -> PastedType {
        TypePaster::paste(&self.display(), ty)
    }
}

impl ShallowResolution for TypeChecker {
    fn shallow(&self, value: &Type) -> Type {
        self.unifier.shallow(value)
    }
}

impl CalleePassings for TypeChecker {
    fn pass_call_argument(
        &mut self,
        site: &ArgumentSite<'_>,
        parameter: &Type,
        value: &TypedExpr,
    ) -> Result<Borrow, Diagnostic> {
        CalleePassing::new(self).pass_call_argument(site, parameter, value)
    }
}

impl SharedPassingRules for TypeChecker {
    fn shared_variable_group<'g>(
        &'g self,
        group: &'g SharedGroup,
        callee: Option<&'g TypedExpr>,
    ) -> SharedVariableGroup<'g> {
        TypeChecker::shared_variable_group(self, group, callee)
    }

    fn shared_member_passing<'g>(
        &'g self,
        callee: Option<&'g TypedExpr>,
    ) -> SharedMemberPassing<'g> {
        TypeChecker::shared_member_passing(self, callee)
    }
}

impl BorrowedStringViews for TypeChecker {
    fn view_borrowed_strings_beside_views(
        &mut self,
        positions: impl Iterator<Item = usize> + Clone,
        arguments: &mut [TypedArgument],
    ) -> Result<(), Diagnostic> {
        StringViewCalls::new(self).view_borrowed_strings_beside_views(positions, arguments)
    }
}

impl StringViewRules for TypeChecker {
    fn string_views(&self) -> StringViews<'_> {
        TypeChecker::string_views(self)
    }
}
