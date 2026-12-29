use super::changed_fields::ChangedFields;
use super::{ParameterCallRequest, ParameterSlot};
use crate::diagnostic::{Diagnostic, DiagnosticCode};
use crate::types::access::FormContext;
use crate::types::borrowed_items::ArgumentSite;
use crate::types::expectation::Expectation;
use crate::types::forms::{
    ArgumentPassings, Bindings, BorrowedItemsExplanations, CalleeParameterFacts, CalleePassings,
    ChangedParameters, DeferredCallChecks, LiteralDefaultNotes, PastedTypes, PlaceReads,
    ShallowResolution, TypeFitting, UnknownResolution,
};
use crate::types::pasted_type::PastedType;
use crate::types::problems::{AssumedCollectionProblems, LiteralDefaultProblems};
use crate::types::ty::Type;
use crate::types::typed::PendingModeCheck;
use crate::types::typed::{Borrow, TypedExpr, TypedExprKind, TypedLeaf};

pub(in crate::types) struct CalleePassing<'c, C> {
    context: &'c mut C,
}

impl<'c, C> CalleePassing<'c, C>
where
    C: ArgumentPassings
        + CalleeParameterFacts
        + ChangedParameters
        + DeferredCallChecks
        + BorrowedItemsExplanations
        + TypeFitting
        + Bindings
        + ShallowResolution
        + UnknownResolution
        + PastedTypes
        + PlaceReads,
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
        if let Some(passed) = self.context.pass_written_receiver(site, parameter, value) {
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
            Some(TypedExprKind::Leaf(TypedLeaf::Global(binding, _))) => *binding,
            _ => return self.context.pass_to_parameter(parameter, value),
        };
        let slot = ParameterSlot {
            function,
            position: site.position,
        };
        if let TypedExprKind::Borrow(kind, _) = &value.kind
            && !self.context.written_at(slot.function, slot.position)
            && !self.context.shallow(parameter).is_reference()
            && let Type::Ref(_, referent) | Type::Mut(_, referent) = &value.ty
        {
            let lent = self.context.lent_to(slot.function, referent).clone();
            self.context
                .fit(Expectation::plain(parameter), &lent, value.span)
                .map_err(|diagnostic| {
                    self.explain_assumed_collection(slot, &value.ty, diagnostic)
                })?;
            self.context.check_mode_later(PendingModeCheck {
                callee: slot.function,
                position: slot.position,
                kind: *kind,
                span: value.span,
            });
            return Ok(Borrow::None);
        }
        let changed = self.changed_field_parameter(site, parameter, value);
        self.context
            .pass_to_parameter(changed.as_ref().unwrap_or(parameter), value)
            .map_err(|diagnostic| self.explain_literal_default(slot, diagnostic))
            .inspect_err(|diagnostic| {
                self.request_parameter_call_label(slot, &value.ty, diagnostic)
            })
            .map_err(|diagnostic| {
                (self.context).explain_borrowed_items(site, &value.ty, diagnostic)
            })
            .map_err(|diagnostic| self.explain_assumed_collection(slot, &value.ty, diagnostic))
    }

    fn changed_field_parameter(
        &self,
        site: &ArgumentSite<'_>,
        parameter: &Type,
        value: &TypedExpr,
    ) -> Option<Type> {
        ChangedFields::new(self.context, site.callee)
            .type_changed_at(site.position, value)
            .filter(|_| !self.context.shallow(parameter).is_reference())
            .map(|_| Type::mutable(parameter.clone()))
    }

    fn explain_assumed_collection(
        &self,
        slot: ParameterSlot,
        found: &Type,
        diagnostic: Diagnostic,
    ) -> Diagnostic {
        let Some(assumption) = (self.context).assumed_collection(slot.function, slot.position)
        else {
            return diagnostic;
        };
        let function = self.context.binding_name(slot.function);
        let signature = self.signature_with_parameter(slot, found);
        diagnostic.with_help(AssumedCollectionProblems::help(
            assumption, &function, &signature,
        ))
    }

    fn signature_with_parameter(&self, slot: ParameterSlot, found: &Type) -> PastedType {
        let count = self.context.written_parameter_count(slot.function);
        let parameter = self.context.pasted_as_code(&self.context.resolve(found));
        parameter.signature_with_only_parameter(count, slot.position)
    }

    pub(in crate::types) fn explain_literal_default(
        &self,
        slot: ParameterSlot,
        diagnostic: Diagnostic,
    ) -> Diagnostic {
        if diagnostic.code() != Some(&DiagnosticCode::MISMATCHED_TYPES) {
            return diagnostic;
        }
        let Some(default) = self.context.literal_default(slot.function, slot.position) else {
            return diagnostic;
        };
        let function = self.context.binding_name(slot.function);
        diagnostic
            .with_note(LiteralDefaultProblems::note(default, &function))
            .with_help(LiteralDefaultProblems::help(&function))
    }

    fn request_parameter_call_label(
        &mut self,
        slot: ParameterSlot,
        found: &Type,
        diagnostic: &Diagnostic,
    ) {
        if self.function_type_comes_from_call(slot, found, diagnostic) {
            self.context
                .label_parameter_call_later(ParameterCallRequest {
                    callee: slot.function,
                    position: slot.position,
                    argument: diagnostic.primary().span(),
                });
        }
    }

    fn function_type_comes_from_call(
        &self,
        slot: ParameterSlot,
        found: &Type,
        diagnostic: &Diagnostic,
    ) -> bool {
        diagnostic.code() == Some(&DiagnosticCode::MISMATCHED_TYPES)
            && !self.context.written_at(slot.function, slot.position)
            && !matches!(self.context.shallow(found), Type::Function(..))
    }
}

impl<C: FormContext> CalleePassings for C {
    fn pass_call_argument(
        &mut self,
        site: &ArgumentSite<'_>,
        parameter: &Type,
        value: &TypedExpr,
    ) -> Result<Borrow, Diagnostic> {
        CalleePassing::new(self).pass_call_argument(site, parameter, value)
    }
}

impl<C: FormContext> LiteralDefaultNotes for C {
    fn note_literal_default(&mut self, slot: ParameterSlot, diagnostic: Diagnostic) -> Diagnostic {
        CalleePassing::new(self).explain_literal_default(slot, diagnostic)
    }
}
