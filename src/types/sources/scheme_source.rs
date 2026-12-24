use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::{
    BindingSource, DeclarationSource, DeferralSource, FactSource, GenericSource, RecordSource,
    ReportSource, SubstitutionSource,
};
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::TextSpelling;
use crate::types::bounds::BoundOrigins;
use crate::types::discharge_context::DischargeContext;
use crate::types::entry_success::EntrySuccess;
use crate::types::explanation_sources::ExplanationSources;
use crate::types::fields::FieldBoundProblems;
use crate::types::forms::{GlobalReferences, ReportedErrors, SchemeInstantiation};
use crate::types::generalization::{GeneralizableVariables, Generalization, GeneralizationRules};
use crate::types::generalization_context::GeneralizationContext;
use crate::types::global_types::GlobalTypes;
use crate::types::instantiation::Instantiation;
use crate::types::obligation_queue::ObligationQueue;
use crate::types::obligations::{
    MissingTraitExplanation, ObligationPass, ObligationSolver, OpenItemExplanation, SolverEvent,
};
use crate::types::pinnable_variables::PinnableVariables;
use crate::types::problems::{DestructorProblems, TypeProblems};
use crate::types::receiver_scheme::ReceiverScheme;
use crate::types::result_reopening::ResultReopening;
use crate::types::row_settlement::RowSettlement;
use crate::types::scheme_environment::SchemeEnvironment;
use crate::types::signature_names::SignatureNames;
use crate::types::structural::StructuralTraitPass;
use crate::types::ty::{Bound, Scheme, Type, TypeVar};
use crate::types::type_variables::TypeVariables;
use crate::types::unproven_bound_sources::UnprovenBoundSources;
use crate::types::variable_linking::VariableLinking;

pub(in crate::types) trait SchemeSource {
    fn schemes(&self) -> &SchemeEnvironment;
    fn instantiation(&mut self) -> Instantiation<'_>;
    fn global_types(&mut self) -> GlobalTypes<'_>;
    fn obligation_solver(&mut self, pass: ObligationPass) -> ObligationSolver<'_>;
    fn explanation_sources(&self) -> ExplanationSources<'_>;
}

impl<C: SchemeSource> SchemeInstantiation for C {
    fn instantiate(&mut self, scheme: &Scheme) -> Type {
        self.instantiation().instantiate(scheme)
    }
}

impl<C: SchemeSource> ReportedErrors for C {
    fn follows_reported_error(&self, function: BindingId) -> bool {
        self.schemes().outcomes.follows_reported_error(function)
    }
}

impl<C> GlobalReferences for C
where
    C: SchemeSource + BindingSource + DeclarationSource + FactSource + SubstitutionSource,
{
    fn is_unchecked(&self, binding: BindingId) -> bool {
        self.schemes().order.is_unchecked(binding)
    }

    fn uncallable_method_problem(
        &self,
        binding: BindingId,
        name: &str,
        span: Span,
    ) -> Option<Diagnostic> {
        let traits = self.declarations().traits();
        let defining_trait = traits.methods().trait_defining(binding);
        if defining_trait.is_some_and(|defining| traits.rust_paths().is_destructor(defining)) {
            return Some(DestructorProblems::called(name, span));
        }
        let selfless_methods = &self.collected().checking_facts.selfless_methods;
        let method = selfless_methods.get(binding)?;
        let scheme = (self.schemes().schemes)
            .scheme(binding)
            .expect("a trait method has a scheme before any call");
        let display = self.passing_tables().display();
        let replacement = (display.with_text(TextSpelling::Representation))
            .scheme(&ReceiverScheme::new(scheme, method.trait_binding()).written());
        Some(TypeProblems::selfless_method_call(
            self.bindings().get(method.trait_binding()).name(),
            name,
            &replacement,
            span,
            method.signature(),
        ))
    }

    fn global_type(&mut self, binding: BindingId) -> Type {
        let instantiated = self.global_types().of(binding);
        let literal_defaults = self.collected().literals.literal_defaults();
        if !literal_defaults.defaults_result_of(binding) {
            return instantiated;
        }
        self.unifier_mut()
            .reopen_defaulted_result(instantiated, binding)
    }
}

impl<C> DischargeContext for C
where
    C: SchemeSource
        + BindingSource
        + DeclarationSource
        + DeferralSource
        + FactSource
        + GenericSource
        + RecordSource
        + ReportSource
        + SubstitutionSource,
{
    fn solve_obligations(&mut self, pass: ObligationPass) -> Vec<SolverEvent> {
        let obligations = self.unifier_mut().obligations().take();
        self.obligation_solver(pass).discharge_all(obligations)
    }

    fn obligations(&mut self) -> &mut ObligationQueue {
        self.unifier_mut().obligations()
    }

    fn record_structural_use(&mut self, bound: &Bound, implementor: &Type, span: Span) {
        StructuralTraitPass::new(self).record_structural_use(bound, implementor, span);
    }

    fn unproven_bound_sources(&self) -> UnprovenBoundSources<'_> {
        let environment = self.schemes();
        UnprovenBoundSources {
            declarations: self.declarations(),
            bindings: self.bindings(),
            unifier: self.unifier(),
            display: self.passing_tables().display(),
            projection_check: &self.deferred().projection_check,
            signature_names: SignatureNames::new(
                &environment.schemes,
                &environment.component,
                self.generics(),
            ),
        }
    }

    fn row_settlement(&self) -> RowSettlement<'_> {
        RowSettlement::new(self.unifier(), &self.declarations().traits().table)
    }

    fn missing_trait_explanation(&self) -> MissingTraitExplanation<'_> {
        MissingTraitExplanation::new(self.explanation_sources())
    }

    fn open_item_explanation(&self) -> OpenItemExplanation<'_> {
        OpenItemExplanation::new(self.unifier(), self.explanation_sources())
    }

    fn hold_open_read(
        &mut self,
        problems: FieldBoundProblems,
        read: String,
        origins: BoundOrigins,
    ) {
        (self.deferred_mut().open_annotations).hold(problems, read, origins);
    }

    fn report(&mut self, diagnostic: Diagnostic) {
        self.reports_mut().diagnostics.push(diagnostic);
    }
}

impl<C> GeneralizationContext for C
where
    C: SchemeSource + DeclarationSource + FactSource + GenericSource + SubstitutionSource,
{
    fn is_entry(&self, binding: BindingId) -> bool {
        self.schemes().order.is_entry(binding)
    }

    fn monomorphic_types(&self) -> &[Type] {
        self.schemes().component.monomorphic()
    }

    fn type_variables(&self) -> TypeVariables<'_> {
        TypeVariables::new(self.unifier())
    }

    fn generalizable_variables(&self) -> GeneralizableVariables<'_> {
        GeneralizableVariables::new(
            &self.collected().signatures,
            &self.schemes().component,
            self.read_variables(),
        )
    }

    fn pinnable_variables(&self) -> PinnableVariables<'_> {
        PinnableVariables::new(self.unifier())
    }

    fn generalization_rules(&self, pinnable: FxHashSet<TypeVar>) -> GeneralizationRules {
        let literal_parameters = self.collected().literals.literal_parameters();
        let inclusions = Rc::clone(self.declarations().traits().table.inclusions());
        GeneralizationRules::new(pinnable, literal_parameters, inclusions)
    }

    fn variable_linking(&mut self) -> VariableLinking<'_> {
        SubstitutionSource::variable_linking(self)
    }

    fn entry_success(&mut self) -> EntrySuccess<'_> {
        SubstitutionSource::entry_success(self)
    }

    fn generalization(&mut self, span: Span) -> Generalization<'_> {
        GenericSource::generalization(self, span)
    }
}
