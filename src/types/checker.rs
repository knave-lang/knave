mod collection_capabilities;
mod rust_scheme_context;
pub(super) mod typing_session;

use std::ops::ControlFlow;
use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::admissible_types::AdmissibleTypes;
use super::body_scope::BodyScope;
use super::bounds::ImplBounds;
use super::check_round::{CheckRound, RoundGrowth};
use super::checked_program_assembly::CheckedProgramAssembly;
use super::checked_program_owners::CheckedProgramOwners;
use super::chooser_bounds::ChooserBounds;
use super::clause_check::ClauseCheck;
use super::collected_facts::CollectedFacts;
use super::component_generalization::ComponentGeneralization;
use super::component_signatures::ComponentSignatures;
use super::copy::InferredCopies;
use super::declaration_collection::DeclarationCollection;
use super::declarations::Declarations;
use super::declarations::DeclaredTraits;
use super::declarations::GenericDeclarations;
use super::declarations::TraitDeclarationCollector;
use super::declarations::TypeDeclarationCollector;
use super::deferred_decisions::DeferredDecisions;
use super::definition_facts::DefinitionFacts;
use super::definition_order::DefinitionOrder;
use super::definition_outcomes::DefinitionOutcomes;
use super::definition_signatures::DefinitionSignatures;
use super::display::TypeDisplay;
use super::expectation::Expectation;
use super::fields::StructFieldTraits;
use super::fixed_types::FixedTypes;
use super::forms::ExpectedChildTyping;
use super::generalization::MentionedGenerics;
use super::generic_registry::GenericRegistry;
use super::graph::{Definition, DefinitionGraph};
use super::group_recording::GroupRecording;
use super::impl_absorption::ImplAbsorption;
use super::impl_position::ImplPosition;
use super::implementation_check::ImplementationCheck;
use super::implementation_collector::ImplementationCollector;
use super::index_checks::IndexChecks;
use super::literal_defaults::LiteralDefaults;
use super::literal_parameters::LiteralParameters;
use super::literal_state::LiteralState;
use super::macro_origins::MacroOrigins;
use super::obligation_discharge::ObligationDischarge;
use super::obligations::ObligationPass;
use super::open_annotations::OpenAnnotations;
use super::open_read_settlement::OpenReadSettlement;
use super::passing::PassingTables;
use super::pending::DecidedBorrows;
use super::program_end_checks::ProgramEndChecks;
use super::program_end_sources::ProgramEndSources;
use super::projection_check::ProjectionCheck;
use super::projection_facts::ProjectionFacts;
use super::reports::Reports;
use super::round_errors::RoundErrors;
use super::round_facts::RoundFacts;
use super::rust_definition::RustDefinition;
use super::rust_scheme_assignment::RustSchemeAssignment;
use super::scheme_environment::SchemeEnvironment;
use super::shared_definitions::SharedDefinitions;
use super::sources::{DeferralSource, GenericSource};
use super::trait_claim_check::TraitClaimCheck;
use super::traits::{DerivePass, DerivePassSources};
use super::ty::{Bound, Scheme, Type, TypeVar};
use super::type_variables::TypeVariables;
use super::typed::{Borrow, TypedProgram};
use super::typed_module_builder::TypedModuleBuilder;
use super::typing_records::TypingRecords;
use super::unifier::{LiteralKind, Unifier};
use super::vector_parameters::VectorParameters;
use super::written_type_facts::WrittenTypeFacts;
use super::written_type_lowering::WrittenTypeLowering;
use super::written_type_owners::WrittenTypeOwners;
use super::written_type_records::WrittenTypeRecords;
use super::{TypedDefinition, TypedExpr, TypedExprKind};
use crate::core::{BindingArena, BindingId, ClosureKind, Expr, ExprKind};
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::source::Span;
use typing_session::TypingSession;

pub struct TypeChecker {
    pub(super) bindings: BindingArena,
    pub(super) unifier: Unifier,
    pub(super) declarations: Declarations,
    pub(super) collected: CollectedFacts,
    pub(super) generics: GenericRegistry,
    pub(super) schemes: SchemeEnvironment,
    pub(super) deferred: DeferredDecisions,
    pub(super) records: TypingRecords,
    pub(super) reports: Reports,
}

impl TypeChecker {
    pub(super) fn new<Inline: super::InlineSchemes>(bindings: BindingArena) -> Self {
        Self {
            bindings,
            unifier: Unifier::default(),
            declarations: Declarations::default(),
            collected: CollectedFacts::default(),
            generics: GenericRegistry::default(),
            schemes: SchemeEnvironment::default(),
            deferred: DeferredDecisions::default(),
            records: TypingRecords::new(Inline::template_borrows()),
            reports: Reports::default(),
        }
    }

    fn check_definitions(
        &mut self,
        entry_function: Option<BindingId>,
        graph: &DefinitionGraph,
        absorption: &mut ImplAbsorption,
    ) -> FxHashMap<BindingId, TypedDefinition> {
        let dependencies = graph.dependencies();
        let unchecked = dependencies.unchecked(entry_function.as_slice());
        self.schemes.order = DefinitionOrder::new(unchecked, entry_function);
        let by_binding: FxHashMap<BindingId, &Definition> = graph
            .definitions()
            .iter()
            .map(|definition| (definition.binding, definition))
            .collect();
        let mut typed = FxHashMap::default();
        for component in graph.components() {
            let members: Vec<&Definition> = component
                .iter()
                .filter(|binding| !self.schemes.order.is_unchecked(**binding))
                .map(|binding| by_binding[binding])
                .collect();
            let bindings: Vec<BindingId> = members.iter().map(|member| member.binding).collect();
            let outcomes = &mut self.schemes.outcomes;
            if outcomes.fail_when_blocked(dependencies, &bindings) {
                continue;
            }
            let reported_before = self.reports.diagnostics.len();
            typed.extend(self.check_component(&members));
            let reported_errors = self.reports.diagnostics.len() - reported_before;
            self.schemes
                .outcomes
                .finish_group(dependencies, &bindings, reported_errors);
            let finished = absorption.finish_methods(&bindings);
            self.absorb_impls(&finished, &typed, absorption);
        }
        typed
    }

    fn absorb_impls(
        &mut self,
        impls: &[ImplPosition],
        definitions: &FxHashMap<BindingId, TypedDefinition>,
        absorption: &mut ImplAbsorption,
    ) {
        self.impl_bounds().absorb(impls, definitions, absorption);
        let uses = self.records.structural_uses.impl_uses();
        absorption.settle(uses, &self.unifier, self.declarations.traits().impls());
    }

    pub(super) fn session(&mut self) -> TypingSession<'_> {
        TypingSession {
            bindings: &mut self.bindings,
            declarations: &self.declarations,
            unifier: &mut self.unifier,
            generics: &mut self.generics,
            collected: &mut self.collected,
            schemes: &mut self.schemes,
            deferred: &mut self.deferred,
            records: &mut self.records,
            reports: &mut self.reports,
            scope: BodyScope::default(),
        }
    }

    pub(super) fn admissible_types(&self) -> AdmissibleTypes<'_> {
        AdmissibleTypes::new(self.generics.params(), &self.declarations.traits().table)
    }

    pub(super) fn declared_traits(&self) -> DeclaredTraits<'_> {
        DeclaredTraits::new(self.declarations.traits())
    }

    fn clause_check(&mut self) -> ClauseCheck<'_> {
        let open = self.unifier.fresh();
        let chooser_bounds = ChooserBounds::new(&self.declarations, open);
        ClauseCheck::new(&self.declarations, chooser_bounds, self.display())
    }

    pub(super) fn index_checks(&self) -> IndexChecks<'_> {
        IndexChecks::new(&self.records.template_borrows, self.declarations.types())
    }

    fn definition_facts(&mut self) -> DefinitionFacts<'_> {
        DefinitionFacts::new(&mut self.collected)
    }

    fn passing_tables(&self) -> PassingTables<'_> {
        PassingTables {
            declarations: &self.declarations,
            bindings: &self.bindings,
            generics: self.generics.params(),
            collected: &self.collected,
            enclosing: None,
        }
    }

    pub(super) fn display(&self) -> TypeDisplay<'_> {
        self.passing_tables().display()
    }

    pub(super) fn generic_declarations(&mut self) -> GenericDeclarations<'_> {
        GenericDeclarations::new(&mut self.generics, &mut self.unifier)
    }

    fn impl_bounds(&mut self) -> ImplBounds<'_> {
        let generics = GenericDeclarations::new(&mut self.generics, &mut self.unifier);
        let implied = &self.schemes.implied_bounds;
        ImplBounds::new(&mut self.declarations, implied, generics)
    }

    fn written_type_parts(&mut self) -> (WrittenTypeLowering<'_>, WrittenTypeFacts<'_>) {
        WrittenTypeOwners {
            bindings: &self.bindings,
            declarations: &self.declarations,
            collected: &self.collected,
            generics: GenericDeclarations::new(&mut self.generics, &mut self.unifier),
            records: WrittenTypeRecords {
                projection_check: &mut self.deferred.projection_check,
                diagnostics: &mut self.reports.diagnostics,
            },
        }
        .into_parts()
    }

    pub(super) fn written_types(&mut self) -> WrittenTypeLowering<'_> {
        self.written_type_parts().0
    }

    pub(super) fn type_collector(&mut self) -> TypeDeclarationCollector<'_> {
        let (lowering, facts) = self.written_type_parts();
        TypeDeclarationCollector::new(lowering, facts.bindings, facts.declarations.types())
    }

    fn trait_collector(&mut self) -> TraitDeclarationCollector<'_> {
        TraitDeclarationCollector::new(self.written_types())
    }

    pub(super) fn written_schemes(&mut self) -> DefinitionSignatures<'_> {
        DefinitionSignatures::new(self.written_type_parts())
    }

    fn report_written_projections(&mut self) {
        let (check, facts) = self.projection_parts();
        let problems = check.check_written_projections(&facts);
        self.reports.diagnostics.extend(problems);
    }

    fn derive_pass(&mut self) -> DerivePass<'_> {
        DerivePass::new(DerivePassSources {
            declarations: &mut self.declarations,
            bindings: &self.bindings,
            generics: &mut self.generics,
            unifier: &mut self.unifier,
            changed_structs: &self.records.changed_structs,
            diagnostics: &mut self.reports.diagnostics,
        })
    }

    fn program_end_checks(&mut self) -> ProgramEndChecks<'_> {
        let generics = self.generics.params();
        let display = TypeDisplay::of_declarations(&self.bindings, generics, &self.declarations);
        ProgramEndChecks::new(ProgramEndSources {
            declarations: &self.declarations,
            bindings: &self.bindings,
            display,
            records: &mut self.records,
            diagnostics: &mut self.reports.diagnostics,
            label_requests: &mut self.deferred.label_requests,
        })
    }

    fn projection_parts(&mut self) -> (&mut ProjectionCheck, ProjectionFacts<'_>) {
        let generics = self.generics.params();
        let display = TypeDisplay::of_declarations(&self.bindings, generics, &self.declarations);
        let facts = ProjectionFacts {
            bindings: &self.bindings,
            projections: self.declarations.traits().table.projections(),
            unifier: &self.unifier,
            display,
        };
        (&mut self.deferred.projection_check, facts)
    }

    fn check_component(&mut self, members: &[&Definition]) -> Vec<(BindingId, TypedDefinition)> {
        let mut assignment = RustSchemeAssignment::new(self);
        let inferred: Vec<&Definition> = members
            .iter()
            .copied()
            .filter(|member| !assignment.assign_rust_scheme(member))
            .collect();
        let mut signatures = ComponentSignatures::default();
        for member in &inferred {
            self.prepare_member(member, &mut signatures);
        }
        let group = members.iter().map(|member| member.binding);
        self.schemes.order.open_component(group);
        let mut typed: Vec<(BindingId, TypedExpr)> = Vec::new();
        for member in &inferred {
            match self.infer_member(member) {
                Ok(value) => typed.push((member.binding, value)),
                Err(diagnostic) => {
                    if let Some(reported) = signatures.unrepeated(member.binding, diagnostic) {
                        self.reports.diagnostics.push(reported);
                    }
                    self.schemes.outcomes.fail([member.binding]);
                    let failed = self.generic_declarations().failed_scheme();
                    self.schemes.schemes.settle(member.binding, failed);
                }
            }
        }
        let failed_writes = self.session().open_collections().close();
        self.reports.diagnostics.extend(failed_writes);
        let decided = self.decide_pending_borrows();
        self.session().reopened_positions().close();
        for (binding, value) in &mut typed {
            decided.patch(value);
            self.borrow_viewed_result(*binding, value);
        }
        ObligationDischarge::new(&mut self.session())
            .discharge_obligations(ObligationPass::Deferring);
        let generics: Vec<(BindingId, &TypedExpr)> = typed
            .iter()
            .map(|(binding, value)| (*binding, value))
            .collect();
        ComponentGeneralization::new(&mut self.session())
            .generalize_component(&generics, signatures.most_params());
        let mut results = Vec::new();
        for (binding, value) in typed {
            let signature = signatures.get(binding);
            let written_result = signatures.writes_function_result(binding);
            let scheme = self.finish_scheme(binding, &value, signature);
            self.schemes.schemes.settle(binding, scheme.clone());
            let span = members
                .iter()
                .find(|member| member.binding == binding)
                .map_or(value.span, |member| member.span);
            let definition = TypedDefinition {
                binding,
                scheme,
                value,
                span,
                written_result,
            };
            results.push((binding, definition));
        }
        self.group_recording().record(&results);
        let schemes = &self.schemes.schemes;
        let rust_definitions =
            (members.iter()).filter_map(|member| RustDefinition::typed_in(member, schemes));
        results.extend(rust_definitions);
        self.schemes.component.clear();
        self.schemes.order.close_component();
        results
    }

    fn group_recording(&mut self) -> GroupRecording<'_> {
        let rust_types = self.declarations.types().rust_types();
        let vectors = VectorParameters::new(rust_types, &self.generics, &self.unifier);
        GroupRecording::new(&mut self.collected, vectors, &self.unifier)
    }

    fn borrow_viewed_result(&mut self, binding: BindingId, value: &mut TypedExpr) {
        let Type::Function(kind, parameters, result) = self.unifier.resolve(&value.ty) else {
            return;
        };
        if !result.is_held_as_view() {
            return;
        }
        let borrowed = Type::Function(kind, parameters, Box::new(Type::shared(*result)));
        value.ty = borrowed.clone();
        self.schemes.component.expect(binding, borrowed);
    }

    fn prepare_member(&mut self, member: &Definition, signatures: &mut ComponentSignatures) {
        if let Some((signature, _)) = self.collected.signatures.get(&member.binding).cloned() {
            let lowered = (self.written_schemes()).lower_signature(&signature, member.binding);
            match lowered.map(|lowered| lowered.reported_into(&mut self.reports.diagnostics)) {
                Ok(scheme) => {
                    if self
                        .declarations
                        .traits()
                        .impl_methods
                        .contains_key(&member.binding)
                    {
                        self.schemes
                            .implied_bounds
                            .mark_impl_generics(&scheme.params);
                    }
                    self.schemes
                        .component
                        .expect(member.binding, scheme.body.clone());
                    signatures.record_lowered(member.binding, scheme);
                }
                Err(diagnostic) => {
                    signatures.record_refusal(member.binding, &diagnostic);
                    self.reports.diagnostics.push(diagnostic);
                    self.schemes
                        .component
                        .expect(member.binding, self.unifier.fresh());
                }
            }
            return;
        }
        if let Some(pinned) = self.schemes.schemes.pinned(member.binding).cloned() {
            let pinned = self.open_unpinned_parameters(&pinned);
            let reopened =
                (self.session().reopened_positions()).reopen_borrowed_copies(pinned, member.span);
            self.schemes.component.expect(member.binding, reopened);
            return;
        }
        let shape = self.unwritten_shape(member.value);
        self.schemes.component.expect(member.binding, shape);
    }

    fn open_unpinned_parameters(&mut self, pinned: &Type) -> Type {
        let fresh = MentionedGenerics::of(pinned)
            .into_ids()
            .into_iter()
            .map(|generic| (generic, self.unifier.fresh()))
            .collect();
        pinned.substitute(&fresh)
    }

    fn decide_pending_borrows(&mut self) -> DecidedBorrows {
        let pending = std::mem::take(&mut self.deferred.borrows.of_arguments);
        let mut decided = FxHashMap::default();
        for (id, pending) in pending.iter().enumerate() {
            let decision = self.session().argument_passing().decide(pending);
            let borrow = decision.unwrap_or_else(|diagnostic| {
                self.reports.diagnostics.push(diagnostic);
                Borrow::None
            });
            decided.insert(id, borrow);
        }
        DecidedBorrows::new(decided)
    }

    fn unwritten_shape(&mut self, value: &Expr) -> Type {
        let ExprKind::Fn(lambda) = value.kind() else {
            return self.unifier.fresh();
        };
        let parameters = lambda.params.iter().map(|_| self.unifier.fresh()).collect();
        Type::Function(ClosureKind::Fn, parameters, Box::new(self.unifier.fresh()))
    }

    fn infer_member(&mut self, member: &Definition) -> Result<TypedExpr, Diagnostic> {
        let expected = self.schemes.component.expected(member.binding).clone();
        let signatures = &self.collected.signatures;
        let signature = signatures.get(&member.binding).map(|(_, span)| *span);
        let expectation = Expectation::of_definition(&expected, signature);
        self.session().type_child_against(member.value, expectation)
    }

    fn finish_scheme(
        &mut self,
        binding: BindingId,
        value: &TypedExpr,
        signature: Option<&Scheme>,
    ) -> Scheme {
        let inferred = self
            .unifier
            .resolve(self.schemes.component.expected(binding));
        if let Some(signature) = signature {
            return Scheme {
                lifetimes: signature.lifetimes.clone(),
                params: signature.params.clone(),
                body: inferred,
            };
        }
        if matches!(value.kind, TypedExprKind::Fn(_)) {
            let mut params = self.session().scheme_generics().mentioned_in(&inferred);
            for param in &mut params {
                for bound in &mut param.bounds {
                    bound.argument = bound
                        .argument
                        .as_ref()
                        .map(|argument| self.unifier.resolve(argument));
                }
            }
            return Scheme {
                lifetimes: Vec::new(),
                params,
                body: inferred,
            };
        }
        self.schemes.component.hold_monomorphic(inferred.clone());
        Scheme::monomorphic(inferred)
    }

    pub(super) fn default_literal(&mut self, var: TypeVar, literal: LiteralKind, span: Span) {
        self.session()
            .generalization(span)
            .default_literal(var, literal);
    }

    pub(super) fn self_plain_bounds(&self, var: TypeVar) -> Vec<Bound> {
        let bounds = self.type_variables().self_plain_bounds(var);
        self.declarations
            .traits()
            .table
            .inclusions()
            .generic_bounds(bounds)
    }

    pub(super) fn type_variables(&self) -> TypeVariables<'_> {
        TypeVariables::new(&self.unifier)
    }

    fn implementation_check(&self) -> ImplementationCheck<'_> {
        ImplementationCheck::new(&self.bindings, &self.declarations, self.display())
    }

    fn implementation_collector(&self) -> ImplementationCollector<'_> {
        ImplementationCollector::new(self.declared_traits())
    }

    fn struct_field_traits(&self) -> StructFieldTraits<'_> {
        StructFieldTraits::new(&self.declarations, self.generics.params())
    }

    fn trait_claim_check(&self) -> TraitClaimCheck<'_> {
        TraitClaimCheck::new(self.passing_tables(), &self.unifier)
    }
}

impl TypeChecker {
    pub fn check<Inline: super::InlineSchemes>(
        program: &crate::expand::Program,
        graph: &DefinitionGraph,
        changed_structs: &FxHashSet<BindingId>,
        inferred_copies: &InferredCopies,
        pinned: &FxHashMap<BindingId, Type>,
        literal_defaults: LiteralDefaults,
        default_literal_parameters: bool,
    ) -> Result<TypedProgram, Diagnostics> {
        let literal_parameters = if default_literal_parameters {
            LiteralParameters::Default
        } else {
            LiteralParameters::KeepOpen
        };
        let configured = |facts: &RoundFacts| {
            let mut checker = Self::new::<Inline>(program.bindings.clone());
            checker.records.checking = facts.checking();
            checker.records.changed_structs = changed_structs.clone();
            checker.schemes = SchemeEnvironment::new(pinned.clone());
            checker.collected.literals = LiteralState::new(
                literal_defaults.clone(),
                inferred_copies.clone(),
                literal_parameters,
            );
            checker.deferred.vector_bases = facts.vector_bases().clone();
            checker.deferred.open_annotations =
                OpenAnnotations::new(Rc::clone(facts.settled_reads()));
            checker.collected.call_origins = MacroOrigins::new(Rc::clone(&program.call_origins));
            checker
        };
        let mut facts = RoundFacts::default();
        loop {
            let round = configured(&facts).check_program(program, graph, &facts);
            let settled =
                OpenReadSettlement::new(program, graph, facts.settled_reads()).after(round);
            match settled.next() {
                ControlFlow::Break(checked) => return checked,
                ControlFlow::Continue((growth, checking)) => facts.grow(growth, checking),
            }
        }
    }

    fn check_program(
        mut self,
        program: &crate::expand::Program,
        graph: &DefinitionGraph,
        facts: &RoundFacts,
    ) -> CheckRound {
        self.schemes.outcomes = DefinitionOutcomes::new(graph.reach().unreached());
        let prelude = &mut self.collected.checking_facts.prelude_definitions;
        prelude.record_prelude(&program.modules, &program.pending_definitions);
        DeclarationCollection::new(&mut self).collect(&program.modules, graph, facts);
        self.impl_bounds().seed(facts.seeds());
        let mut round = ImplAbsorption::new(self.declarations.traits().impls());
        let mut definitions = self.check_definitions(program.entry.function, graph, &mut round);
        super::finalize::Finalizer::new(&mut self).definitions(graph.order(), &mut definitions);
        self.absorb_impls(&round.every_impl(), &definitions, &mut round);
        if let Some(grown) = round.into_rerun() {
            return CheckRound::Grown(RoundGrowth::ImplBounds(grown), self.records.checking);
        }
        let shared = self.deferred.open_annotations.take_requested();
        if !shared.is_empty() {
            return CheckRound::Grown(RoundGrowth::SharedFields(shared), self.records.checking);
        }
        ObligationDischarge::new(&mut self.session()).discharge_obligations(ObligationPass::Final);
        self.report_written_projections();
        let shared = SharedDefinitions::new(&self.schemes.schemes, graph.dependencies());
        let errors = RoundErrors::of(&self.reports.diagnostics, program, shared);
        let open = (self.deferred.open_annotations).end_round(&self.unifier, errors.as_ref());
        FixedTypes::new(&self.unifier).rewrite_fixed(&open, &mut definitions, &mut self.records);
        self.program_end_checks().check(program, &definitions);
        let unsettled = self.session().open_collections().unsettled();
        let typed_modules = program
            .modules
            .iter()
            .map(|module| TypedModuleBuilder::build(module, &mut definitions))
            .collect();
        let assembly = self.into_program_assembly();
        match assembly.assemble(typed_modules, program, open) {
            CheckRound::Checked(typed) => unsettled.round(Ok(*typed), program, graph),
            failed => failed,
        }
    }

    fn into_program_assembly(self) -> CheckedProgramAssembly {
        CheckedProgramAssembly::new(CheckedProgramOwners {
            bindings: self.bindings,
            declarations: self.declarations,
            collected: self.collected,
            generics: self.generics,
            implied_bounds: self.schemes.implied_bounds,
            deferred: self.deferred,
            records: self.records,
            reports: self.reports,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::TypeChecker;
    use crate::core::{
        BindingArena, BindingId, BindingInfo, BindingKind, Expr, ExprKind, FieldLabel,
        FieldSpelling, Leaf, Literal, ModuleId,
    };
    use crate::source::{SourceId, Span};
    use crate::types::DroppedInlineSchemes;
    use crate::types::definition_order::DefinitionOrder;
    use crate::types::forms::{ExpressionForm, MacroFieldReads, VariableReference};
    use crate::types::graph::Definition;
    use crate::types::macro_call_sites::MacroCallSites;
    use crate::types::macro_origins::MacroOrigins;
    use rustc_hash::FxHashSet;

    struct FieldReadFixture {
        checker: TypeChecker,
    }

    impl FieldReadFixture {
        const MACRO: &str = "read-field";
        const MACRO_CALL: usize = 10;
        const KEY_MACRO_CALL: usize = 20;
        const WRITTEN: usize = 30;

        fn new() -> Self {
            let call_sites = [Self::MACRO_CALL, Self::KEY_MACRO_CALL].map(MacroCallSites::span);
            let calls = MacroCallSites::new(Self::MACRO, call_sites.to_vec());
            let mut checker = TypeChecker::new::<DroppedInlineSchemes>(BindingArena::default());
            checker.collected.call_origins = MacroOrigins::new(Rc::new(calls));
            Self { checker }
        }

        fn read(&mut self, label: usize, read: usize) -> Option<Rc<str>> {
            let label = FieldLabel {
                name: Rc::from("name"),
                span: MacroCallSites::span(label),
                spelling: FieldSpelling::Keyword,
            };
            let span = MacroCallSites::span(read);
            self.checker.session().record_macro_field_read(&label, span);
            self.checker.records.macro_field_reads.get(&span).cloned()
        }
    }

    #[test]
    fn a_macro_that_reads_a_written_field_is_recorded() {
        let read =
            FieldReadFixture::new().read(FieldReadFixture::WRITTEN, FieldReadFixture::MACRO_CALL);
        assert_eq!(read.as_deref(), Some(FieldReadFixture::MACRO));
    }

    #[test]
    fn a_macro_that_reads_a_field_a_macro_names_is_not_recorded() {
        let read = FieldReadFixture::new().read(
            FieldReadFixture::KEY_MACRO_CALL,
            FieldReadFixture::MACRO_CALL,
        );
        assert!(read.is_none());
    }

    #[test]
    fn a_written_read_is_not_recorded() {
        let read =
            FieldReadFixture::new().read(FieldReadFixture::WRITTEN, FieldReadFixture::WRITTEN);
        assert!(read.is_none());
    }

    #[test]
    fn a_checked_component_is_no_longer_the_recursive_group() {
        let mut checker = TypeChecker::new::<DroppedInlineSchemes>(BindingArena::default());
        let span = MacroCallSites::span(0);
        let value = Expr::new(ExprKind::Leaf(Leaf::Literal(Literal::Bool(true))), span);
        let member = Definition {
            binding: BindingId::from_index(0),
            value: &value,
            span,
        };
        let checked = checker.check_component(&[&member]);
        assert_eq!(checked.len(), 1);
        assert!(checker.schemes.order.recursive_group().is_empty());
    }

    struct GlobalReferenceFixture {
        checker: TypeChecker,
        span: Span,
    }

    impl GlobalReferenceFixture {
        fn new() -> Self {
            Self {
                checker: TypeChecker::new::<DroppedInlineSchemes>(BindingArena::default()),
                span: Span::new(SourceId::new(0), 0..0),
            }
        }

        fn rejects_a_compile_time_only_global(&mut self) -> bool {
            let binding = self.checker.bindings.add(BindingInfo::new(
                "hidden".into(),
                BindingKind::Global(ModuleId::new(0)),
                None,
            ));
            self.checker.schemes.order =
                DefinitionOrder::new(FxHashSet::from_iter([binding]), None);
            VariableReference::new(binding, self.span)
                .type_against(&mut self.checker.session(), None)
                .is_err()
        }
    }

    #[test]
    fn a_compile_time_only_global_is_rejected() {
        let mut fixture = GlobalReferenceFixture::new();
        assert!(fixture.rejects_a_compile_time_only_global());
    }
}
