use super::{CalleeParameter, ParameterCallRequest};
use crate::diagnostic::{Diagnostic, DiagnosticCode};
use crate::types::assumed_collection_problems::AssumedCollectionProblems;
use crate::types::borrowed_items::ArgumentSite;
use crate::types::expectation::Expectation;
use crate::types::forms::{
    ArgumentPassings, Bindings, BorrowedItemsExplanations, CalleeParameterFacts,
    DeferredCallChecks, PastedTypes, ShallowResolution, TypeFitting, UnknownResolution,
};
use crate::types::pasted_type::PastedType;
use crate::types::problems::TypeProblems;
use crate::types::ty::Type;
use crate::types::typed::{Borrow, PendingModeCheck, TypedExpr, TypedExprKind, TypedLeaf};

pub(in crate::types) struct CalleePassing<'c, C> {
    context: &'c mut C,
}

impl<'c, C> CalleePassing<'c, C>
where
    C: ArgumentPassings
        + CalleeParameterFacts
        + DeferredCallChecks
        + BorrowedItemsExplanations
        + TypeFitting
        + Bindings
        + ShallowResolution
        + UnknownResolution
        + PastedTypes,
{
    pub(in crate::types) fn new(context: &'c mut C) -> Self {
        Self { context }
    }

    pub(in crate::types) fn pass_call_argument(
        &mut self,
        site: &ArgumentSite<'_>,
        parameter: &Type,
        value: &TypedExpr,
    ) -> Result<Borrow, Diagnostic> {
        if let Type::Ref(_, referent) = self.context.shallow(parameter)
            && value.kind.is_dereference()
            && site
                .callee
                .is_some_and(|callee| self.context.is_template_callee(callee))
            && self.context.passes_as_written(value)
        {
            return self
                .context
                .fit(Expectation::plain(&referent), &value.ty, value.span)
                .map(|()| Borrow::Shared);
        }
        if let Some(passed) = self.context.pass_held_view(site.callee, parameter, value) {
            return passed;
        }
        self.pass_to_callee(site, parameter, value)
    }

    fn pass_to_callee(
        &mut self,
        site: &ArgumentSite<'_>,
        parameter: &Type,
        value: &TypedExpr,
    ) -> Result<Borrow, Diagnostic> {
        let function = match site.callee.map(|callee| &callee.kind) {
            Some(TypedExprKind::Leaf(TypedLeaf::Global(binding))) => *binding,
            _ => return self.context.pass_to_parameter(parameter, value),
        };
        let call = CalleeParameter {
            function,
            position: site.position,
        };
        if let TypedExprKind::Borrow(kind, _) = &value.kind
            && !self.context.written_at(call.function, call.position)
            && !self.context.shallow(parameter).is_reference()
            && let Type::Ref(_, referent) | Type::Mut(_, referent) = &value.ty
        {
            self.context
                .fit(Expectation::plain(parameter), referent, value.span)
                .map_err(|diagnostic| {
                    self.explain_assumed_collection(call, &value.ty, diagnostic)
                })?;
            self.context.check_mode_later(PendingModeCheck {
                callee: call.function,
                position: call.position,
                kind: *kind,
                span: value.span,
            });
            return Ok(Borrow::None);
        }
        self.context
            .pass_to_parameter(parameter, value)
            .map_err(|diagnostic| self.explain_literal_default(call, diagnostic))
            .inspect_err(|diagnostic| {
                self.request_parameter_call_label(call, &value.ty, diagnostic)
            })
            .map_err(|diagnostic| {
                (self.context).explain_borrowed_items(site, &value.ty, diagnostic)
            })
            .map_err(|diagnostic| self.explain_assumed_collection(call, &value.ty, diagnostic))
    }

    fn explain_assumed_collection(
        &self,
        call: CalleeParameter,
        found: &Type,
        diagnostic: Diagnostic,
    ) -> Diagnostic {
        let Some(assumption) = (self.context).assumed_collection(call.function, call.position)
        else {
            return diagnostic;
        };
        let function = self.context.binding_name(call.function);
        let signature = self.signature_with_parameter(call, found);
        diagnostic.with_help(AssumedCollectionProblems::help(
            assumption, &function, &signature,
        ))
    }

    fn signature_with_parameter(&self, call: CalleeParameter, found: &Type) -> PastedType {
        let count = self.context.written_parameter_count(call.function);
        let parameter = self.context.pasted(&self.context.resolve(found));
        parameter.signature_with_only_parameter(count, call.position)
    }

    pub(in crate::types) fn explain_literal_default(
        &self,
        call: CalleeParameter,
        diagnostic: Diagnostic,
    ) -> Diagnostic {
        if diagnostic.code() != Some(&DiagnosticCode::MISMATCHED_TYPES) {
            return diagnostic;
        }
        let Some(default) = self.context.literal_default(call.function, call.position) else {
            return diagnostic;
        };
        let function = self.context.binding_name(call.function);
        diagnostic
            .with_note(TypeProblems::literal_default_note(default, &function))
            .with_help(TypeProblems::literal_default_help(default, &function))
    }

    fn request_parameter_call_label(
        &mut self,
        call: CalleeParameter,
        found: &Type,
        diagnostic: &Diagnostic,
    ) {
        if self.function_type_comes_from_call(call, found, diagnostic) {
            self.context
                .label_parameter_call_later(ParameterCallRequest {
                    callee: call.function,
                    position: call.position,
                    argument: diagnostic.primary().span(),
                });
        }
    }

    fn function_type_comes_from_call(
        &self,
        call: CalleeParameter,
        found: &Type,
        diagnostic: &Diagnostic,
    ) -> bool {
        diagnostic.code() == Some(&DiagnosticCode::MISMATCHED_TYPES)
            && !self.context.written_at(call.function, call.position)
            && !matches!(self.context.shallow(found), Type::Function(..))
    }
}
