use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::receiver_scheme::ReceiverScheme;
use super::{BindingAccess, DeclarationAccess, FactAccess, GenericAccess, SubstitutionAccess};
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::entry_success::EntrySuccess;
use crate::types::explanation_sources::ExplanationSources;
use crate::types::forms::{GlobalReferences, ReportedErrors, SchemeInstantiation};
use crate::types::generalization::{
    GeneralizableVariables, Generalization, GeneralizationContext, GeneralizationRules,
    NeverResult, ResultSettlement,
};
use crate::types::global_types::GlobalTypes;
use crate::types::instantiation::Instantiation;
use crate::types::literal_parameters::LiteralParameters;
use crate::types::obligations::{ObligationPass, ObligationSolver};
use crate::types::pinnable_variables::PinnableVariables;
use crate::types::problems::{DestructorProblems, TypeProblems};
use crate::types::result_reopening::ResultReopening;
use crate::types::scheme_environment::SchemeEnvironment;
use crate::types::ty::{Scheme, Type, TypeVar};
use crate::types::type_paster::TypePaster;
use crate::types::type_variables::TypeVariables;
use crate::types::variable_linking::VariableLinking;

pub(in crate::types) trait SchemeAccess {
    fn schemes(&self) -> &SchemeEnvironment;
    fn instantiation(&mut self) -> Instantiation<'_>;
    fn global_types(&mut self) -> GlobalTypes<'_>;
    fn result_settlement(&mut self) -> ResultSettlement<'_>;
    fn obligation_solver(&mut self, pass: ObligationPass) -> ObligationSolver<'_>;
    fn explanation_sources(&self) -> ExplanationSources<'_>;
}

impl<C: SchemeAccess> SchemeInstantiation for C {
    fn instantiate(&mut self, scheme: &Scheme) -> Type {
        self.instantiation().instantiate(scheme)
    }
}

impl<C: SchemeAccess> ReportedErrors for C {
    fn follows_reported_error(&self, function: BindingId) -> bool {
        self.schemes().outcomes.follows_reported_error(function)
    }
}

impl<C> GlobalReferences for C
where
    C: SchemeAccess + BindingAccess + DeclarationAccess + FactAccess + SubstitutionAccess,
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
        let replacement = TypePaster::paste_scheme_as_code(
            &display,
            &ReceiverScheme::new(scheme, method.trait_binding()).written(),
        );
        Some(TypeProblems::selfless_method_call(
            self.bindings().get(method.trait_binding()).name(),
            name,
            &replacement,
            span,
            method.signature(),
        ))
    }

    fn referenced_global(&mut self, binding: BindingId, span: Span) -> BindingId {
        let copies = self.copies_mut();
        copies.calls.callee_at(binding, span, &copies.copied)
    }

    fn global_type(&mut self, binding: BindingId) -> Type {
        let instantiated = self.global_types().of(binding);
        let instantiated = NeverResult::opened(instantiated, || self.unifier_mut().fresh());
        let literal_defaults = self.collected().literals.literal_defaults();
        if !literal_defaults.defaults_result_of(binding) {
            return instantiated;
        }
        self.unifier_mut()
            .reopen_defaulted_result(instantiated, binding)
    }
}

impl<C> GeneralizationContext for C
where
    C: SchemeAccess + DeclarationAccess + FactAccess + GenericAccess + SubstitutionAccess,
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
        let checked = self.schemes().order.recursive_group();
        let literal_parameters = if self.collected().copies.calls.copy_any(checked) {
            LiteralParameters::KeepEveryOneOpen
        } else {
            self.collected().literals.literal_parameters()
        };
        let inclusions = Rc::clone(self.declarations().traits().table.inclusions());
        GeneralizationRules::new(pinnable, literal_parameters, inclusions)
    }

    fn variable_linking(&mut self) -> VariableLinking<'_> {
        SubstitutionAccess::variable_linking(self)
    }

    fn entry_success(&mut self) -> EntrySuccess<'_> {
        SubstitutionAccess::entry_success(self)
    }

    fn generalization(&mut self, span: Span) -> Generalization<'_> {
        GenericAccess::generalization(self, span)
    }
}
