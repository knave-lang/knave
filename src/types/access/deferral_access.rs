use super::{BindingAccess, DeclarationAccess, FactAccess, RecordAccess, SubstitutionAccess};
use crate::core::{AutoborrowedReceiver, ParsedTemplate};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::borrowed_items::ArgumentSite;
use crate::types::deferred_decisions::DeferredDecisions;
use crate::types::fields::{FieldBounds, OpenFieldReads};
use crate::types::forms::{
    ArgumentPassings, DeferredCallChecks, DeferredKeyBorrows, FieldReadSources, OpenWrites,
    PendingBorrows, PlainTypeDisplays, TryConversions, UpdateBounds, VectorBases,
};
use crate::types::key_borrow::KeyBorrow;
use crate::types::open_collections::OpenCollections;
use crate::types::open_write::OpenWrite;
use crate::types::passing::{ArgumentPassing, ParameterCallRequest, PassingBorrows};
use crate::types::reopened_positions::ReopenedPositions;
use crate::types::template_ties::TemplateTies;
use crate::types::try_conversion::TryConversion;
use crate::types::try_source::TrySource;
use crate::types::ty::Type;
use crate::types::typed::PendingModeCheck;
use crate::types::typed::{Borrow, TypedExpr};

pub(in crate::types) trait DeferralAccess {
    fn deferred(&self) -> &DeferredDecisions;
    fn deferred_mut(&mut self) -> &mut DeferredDecisions;
    fn passing_borrows(&mut self) -> PassingBorrows<'_>;
    fn argument_passing(&mut self) -> ArgumentPassing<'_>;
    fn reopened_positions(&mut self) -> ReopenedPositions<'_>;
    fn open_collections(&mut self) -> OpenCollections<'_>;
    fn try_conversion(&mut self) -> TryConversion<'_>;
    fn open_field_reads(&mut self) -> OpenFieldReads<'_>;
}

impl<C: DeferralAccess> DeferredKeyBorrows for C {
    fn defer_key_borrow(&mut self, borrow: KeyBorrow) {
        self.deferred_mut().borrows.of_keys.push(borrow);
    }
}

impl<C: DeferralAccess + FactAccess> DeferredCallChecks for C {
    fn check_mode_later(&mut self, check: PendingModeCheck) {
        self.deferred_mut().mode_checks.push(check);
    }

    fn label_parameter_call_later(&mut self, request: ParameterCallRequest) {
        let callee = self.collected().copies.copied.reader_of(request.callee);
        (self.deferred_mut().label_requests).push(ParameterCallRequest { callee, ..request });
    }
}

impl<C: DeferralAccess + SubstitutionAccess> PendingBorrows for C {
    fn pending_referent(&self, value: &Type) -> Option<Type> {
        let value = self.unifier().shallow(value);
        (self.deferred().borrows.of_arguments.iter())
            .find(|pending| self.unifier().shallow(&Type::Var(pending.var)) == value)
            .map(|pending| self.unifier().resolve(&pending.argument))
            .map(|argument| argument.innermost_referent().clone())
    }

    fn note_changed_field(&mut self, changed: &Type) {
        (self.deferred_mut().borrows.changed_fields).note(changed);
    }
}

impl<C: DeferralAccess> OpenWrites for C {
    fn defer_open_write(&mut self, write: OpenWrite) {
        self.deferred_mut().open_writes.push(write);
    }
}

impl<C: DeferralAccess> VectorBases for C {
    fn is_vector_base(&self, span: Span) -> bool {
        self.deferred().vector_bases.contains(&span)
    }
}

impl<C: DeferralAccess> TryConversions for C {
    fn convert_try_error(
        &mut self,
        source: &TrySource,
        returns: &Type,
        span: Span,
    ) -> Result<(), Diagnostic> {
        self.try_conversion().convert(source, returns, span)
    }
}

impl<C> FieldReadSources for C
where
    C: DeferralAccess + BindingAccess + DeclarationAccess + SubstitutionAccess,
{
    fn field_bounds(&self) -> FieldBounds<'_> {
        FieldBounds::new(self.unifier(), self.declarations(), self.bindings())
    }

    fn open_field_reads(&mut self) -> OpenFieldReads<'_> {
        DeferralAccess::open_field_reads(self)
    }
}

impl<C: FieldReadSources + PlainTypeDisplays + DeferralAccess> UpdateBounds for C {
    fn unbound_update(&self, owner: &Type, span: Span) -> Diagnostic {
        let shown = self.show(owner);
        self.field_bounds().unbound_update(&shown, owner, span)
    }
}

impl<C: DeferralAccess + FactAccess + RecordAccess> ArgumentPassings for C {
    fn is_template_callee(&self, callee: &TypedExpr) -> bool {
        self.records().templates.borrows.is_template(callee)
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
        let templates = &self.records().templates.borrows;
        if !templates.read_template(callee, false, autoborrowed) {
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
