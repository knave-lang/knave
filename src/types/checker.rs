mod collection_capabilities;
mod structural_use_records;

use std::ops::ControlFlow;
use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::admissible_types::AdmissibleTypes;
use super::body_scope::BodyScope;
use super::borrowed_items::BorrowedItemsHelp;
use super::borrowed_items_sources::BorrowedItemsSources;
use super::bounds::{BoundOriginProblems, BoundOrigins, ImplBounds, ImpliedBounds};
use super::callee_borrows::CalleeBorrows;
use super::check_round::{CheckRound, RoundGrowth};
use super::checked_program_assembly::CheckedProgramAssembly;
use super::checked_program_owners::CheckedProgramOwners;
use super::clause_check::ClauseCheck;
use super::collected_facts::CollectedFacts;
use super::component_signatures::ComponentSignatures;
use super::copy::InferredCopies;
use super::copy_requirement::CopyRequirement;
use super::coverage::{ConstructorCatalog, MatchCoverage, WitnessText};
use super::declaration_collection::DeclarationCollection;
use super::declarations::Declarations;
use super::declarations::DeclaredTraits;
use super::declarations::DeclaredTypes;
use super::declarations::GenericDeclarations;
use super::declarations::TraitDeclarationCollector;
use super::declarations::TypeDeclarationCollector;
use super::deferred_decisions::DeferredDecisions;
use super::definition_facts::DefinitionFacts;
use super::definition_outcomes::DefinitionOutcomes;
use super::definition_signatures::DefinitionSignatures;
use super::display::TypeDisplay;
use super::explanation_sources::ExplanationSources;
use super::field_bound_problems::FieldBoundProblems;
use super::field_read_selection::FieldReadSelection;
use super::generalization::Generalization;
use super::generalization_rules::GeneralizationRules;
use super::generic_registry::GenericRegistry;
use super::graph::{Definition, DefinitionGraph};
use super::impl_absorption::ImplAbsorption;
use super::impl_position::ImplPosition;
use super::implementation_check::ImplementationCheck;
use super::implementation_collector::ImplementationCollector;
use super::index_checks::IndexChecks;
use super::instantiation::Instantiation;
use super::literal_parameters::LiteralParameters;
use super::literal_settlement::LiteralSettlement;
use super::literal_state::LiteralState;
use super::locals::Locals;
use super::macro_origins::MacroOrigins;
use super::mentioned_generics::MentionedGenerics;
use super::missing_read::MissingRead;
use super::obligations::MissingTrait;
use super::obligations::MissingTraitExplanation;
use super::obligations::ObligationPass;
use super::obligations::ObligationSolver;
use super::obligations::SolverEvent;
use super::obligations::SolverSources;
use super::obligations::SolverState;
use super::open_annotations::OpenAnnotations;
use super::open_collections::OpenCollections;
use super::open_read_settlement::OpenReadSettlement;
use super::passing::ArgumentPassing;
use super::passing::PassingFacts;
use super::passing::PassingTables;
use super::passing::SharedCall;
use super::passing::SharedGroup;
use super::passing::SharedMemberPassing;
use super::passing::SharedVariableGroup;
use super::pattern_typing::PatternTyping;
use super::peeling::ReferencePeeling;
use super::pinnable_variables::PinnableVariables;
use super::pinning::LiteralDefaults;
use super::place_types::PlaceTypes;
use super::prelude_types::PreludeTypes;
use super::problems::{MismatchContext, TypeProblems};
use super::program_end_checks::ProgramEndChecks;
use super::program_end_sources::ProgramEndSources;
use super::projection_check::ProjectionCheck;
use super::projection_facts::ProjectionFacts;
use super::recursive_try_warning::RecursiveTryWarning;
use super::reopened_positions::ReopenedPositions;
use super::round_facts::RoundFacts;
use super::signature_names::SignatureNames;
use super::string_views::StringViews;
use super::struct_field_traits::StructFieldTraits;
use super::structural::StructuralTraitPass;
use super::template_clauses::ClauseTarget;
use super::trait_claim_check::TraitClaimCheck;
use super::traits::{DerivePass, DerivePassSources, DeriveRules};
use super::try_conversion::TryConversion;
use super::ty::{Bound, GenericId, GenericParam, Scheme, Type, TypeVar};
use super::type_variables::TypeVariables;
use super::typed::{CheckWork, TypedProgram};
use super::typed_module_builder::TypedModuleBuilder;
use super::typing_records::TypingRecords;
use super::unification::Unification;
use super::unifier::{LiteralKind, Unifier};
use super::variable_linking::VariableLinking;
use super::variant_candidates::VariantCandidates;
use super::variant_payloads::VariantPayloads;
use super::wrapper::FunctionValueWrapper;
use super::written_type_facts::WrittenTypeFacts;
use super::written_type_lowering::WrittenTypeLowering;
use super::written_type_records::WrittenTypeRecords;
use super::{TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf};
use crate::core::{
    BindingArena, BindingId, Expr, ExprKind, Leaf, RustTemplate, TypeExpr, TypeExprKind,
};
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::source::Span;

pub struct TypeChecker {
    pub(super) bindings: BindingArena,
    pub(super) unifier: Unifier,
    pub(super) declarations: Declarations,
    pub(super) collected: CollectedFacts,
    pub(super) generics: GenericRegistry,
    pub(super) schemes: FxHashMap<BindingId, Scheme>,
    pub(super) component: FxHashMap<BindingId, Type>,
    pub(super) scope: BodyScope,
    pub(super) unchecked: FxHashSet<BindingId>,
    entry_function: Option<BindingId>,
    pub(super) outcomes: DefinitionOutcomes,
    pub(super) diagnostics: Diagnostics,
    pub(super) warnings: Diagnostics,
    pub(super) open_annotations: super::open_annotations::OpenAnnotations,
    projection_check: ProjectionCheck,
    monomorphic: Vec<Type>,
    pub(super) implied_bounds: ImpliedBounds,
    pub(super) deferred: DeferredDecisions,
    pub(super) vector_bases: FxHashSet<Span>,
    pub(super) records: TypingRecords,
    pub(super) pinned: FxHashMap<BindingId, Type>,
    pub(super) recursive_group: Vec<BindingId>,
    reported_unknown_try_groups: FxHashSet<BindingId>,
    pub(super) checking: CheckWork,
    pub(super) inferring: super::inferred_span::InferredSpan,
}

impl TypeChecker {
    pub(super) fn new<Schemes: super::InlineSchemes>(bindings: BindingArena) -> Self {
        Self {
            bindings,
            unifier: Unifier::default(),
            declarations: Declarations::default(),
            collected: CollectedFacts::default(),
            generics: GenericRegistry::default(),
            schemes: FxHashMap::default(),
            component: FxHashMap::default(),
            scope: BodyScope::default(),
            unchecked: FxHashSet::default(),
            entry_function: None,
            outcomes: DefinitionOutcomes::default(),
            diagnostics: Diagnostics::default(),
            warnings: Diagnostics::default(),
            open_annotations: super::open_annotations::OpenAnnotations::default(),
            projection_check: ProjectionCheck::default(),
            monomorphic: Vec::new(),
            implied_bounds: ImpliedBounds::default(),
            deferred: DeferredDecisions::default(),
            vector_bases: FxHashSet::default(),
            records: TypingRecords::new(Schemes::template_borrows()),
            pinned: FxHashMap::default(),
            recursive_group: Vec::new(),
            reported_unknown_try_groups: FxHashSet::default(),
            checking: CheckWork::default(),
            inferring: super::inferred_span::InferredSpan::default(),
        }
    }

    fn check_definitions(
        &mut self,
        entry_function: Option<BindingId>,
        graph: &DefinitionGraph,
        absorption: &mut ImplAbsorption,
    ) -> FxHashMap<BindingId, TypedDefinition> {
        let dependencies = graph.dependencies();
        self.unchecked = dependencies.unchecked(entry_function.as_slice());
        self.entry_function = entry_function;
        let by_binding: FxHashMap<BindingId, &Definition> = graph
            .definitions()
            .iter()
            .map(|definition| (definition.binding, definition))
            .collect();
        let mut typed = FxHashMap::default();
        for component in graph.components() {
            let members: Vec<&Definition> = component
                .iter()
                .filter(|binding| !self.unchecked.contains(binding))
                .map(|binding| by_binding[binding])
                .collect();
            let bindings: Vec<BindingId> = members.iter().map(|member| member.binding).collect();
            if self.outcomes.fail_when_blocked(dependencies, &bindings) {
                continue;
            }
            let reported_before = self.diagnostics.len();
            typed.extend(self.check_component(&members));
            let reported_errors = self.diagnostics.len() - reported_before;
            self.outcomes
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

    pub(super) fn admissible_types(&self) -> AdmissibleTypes<'_> {
        AdmissibleTypes::new(self.generics.params(), &self.declarations.traits().table)
    }

    pub(super) fn copy_rules(&self) -> super::copy::CopyRules<'_> {
        self.passing_tables().copy_rules()
    }

    pub(super) fn open_read(&self) -> super::open_read::OpenRead<'_> {
        super::open_read::OpenRead::new(self.copy_rules())
    }

    pub(super) fn field_bound(&self) -> super::field_bound::FieldBound<'_> {
        super::field_bound::FieldBound::new(&self.unifier, &self.declarations, &self.bindings)
    }

    pub(super) fn open_field_read(&mut self) -> super::open_field_read::OpenFieldRead<'_> {
        let reads = self.open_annotations.reads_mut();
        super::open_field_read::OpenFieldRead::new(&mut self.unifier, reads, &self.declarations)
    }

    pub(super) fn variant_payloads(&self) -> VariantPayloads<'_> {
        VariantPayloads::new(self.declarations.types())
    }

    pub(super) fn declared_types(&self) -> DeclaredTypes<'_> {
        self.passing_tables().declared_types()
    }

    pub(super) fn declared_traits(&self) -> DeclaredTraits<'_> {
        DeclaredTraits::new(self.declarations.traits())
    }

    pub(super) fn derive_rules(&self) -> DeriveRules<'_> {
        DeriveRules::of(&self.declarations, &self.records.changed_structs)
    }

    pub(super) fn reference_peeling(&self) -> ReferencePeeling<'_> {
        ReferencePeeling::new(&self.unifier)
    }

    fn missing_trait_explanation(&self) -> MissingTraitExplanation<'_> {
        MissingTraitExplanation::new(ExplanationSources {
            declarations: &self.declarations,
            bindings: &self.bindings,
            display: self.display(),
            derive_rules: self.derive_rules(),
        })
    }

    fn literal_settlement(&self) -> LiteralSettlement<'_> {
        LiteralSettlement::new(&self.unifier, &self.declarations.traits().table)
    }

    fn clause_check(&mut self) -> ClauseCheck<'_> {
        let open = self.unifier.fresh();
        ClauseCheck::new(&self.declarations.traits().table, self.display(), open)
    }

    pub(super) fn index_checks(&self) -> IndexChecks<'_> {
        IndexChecks::new(&self.records.template_borrows, self.declarations.types())
    }

    pub(super) fn prelude_types(&self) -> PreludeTypes<'_> {
        PreludeTypes::new(&self.declarations.types().rust_types)
    }

    pub(super) fn function_value_wrapper(&mut self) -> FunctionValueWrapper<'_> {
        FunctionValueWrapper::new(&mut self.bindings)
    }

    pub(super) fn place_types(&self) -> PlaceTypes<'_> {
        PlaceTypes::new(&self.unifier, self.declared_types())
    }

    pub(super) fn string_views(&self) -> StringViews<'_> {
        StringViews::new(&self.unifier, self.place_types())
    }

    pub(super) fn shared_variable_group<'g>(
        &'g self,
        group: &'g SharedGroup,
        callee: Option<&'g TypedExpr>,
    ) -> SharedVariableGroup<'g> {
        let callee = CalleeBorrows::new(callee, &self.records.template_borrows);
        let call = SharedCall { group, callee };
        SharedVariableGroup::new(call, self.passing_tables(), &self.unifier)
    }

    pub(super) fn shared_member_passing<'c>(
        &'c self,
        callee: Option<&'c TypedExpr>,
    ) -> SharedMemberPassing<'c> {
        let callee = CalleeBorrows::new(callee, &self.records.template_borrows);
        SharedMemberPassing::new(self.place_types(), &self.unifier, callee)
    }

    fn definition_facts(&mut self) -> DefinitionFacts<'_> {
        DefinitionFacts::new(&mut self.collected)
    }

    pub(super) fn variant_candidates(&mut self) -> VariantCandidates<'_> {
        let (tables, unifier, _, _) = self.passing_borrows();
        VariantCandidates::new(tables, unifier)
    }

    pub(super) fn pattern_typing(&mut self) -> PatternTyping<'_> {
        let (tables, unifier, _, locals) = self.passing_borrows();
        PatternTyping::new(tables, unifier, locals)
    }

    pub(super) fn unification(&mut self) -> Unification<'_> {
        let (tables, unifier, _, _) = self.passing_borrows();
        tables.unification(unifier)
    }

    pub(super) fn match_coverage(&self) -> MatchCoverage<'_> {
        let catalog = ConstructorCatalog::new(
            self.reference_peeling(),
            self.declarations.types(),
            self.variant_payloads(),
        );
        let text = WitnessText::new(&self.bindings, &self.declarations.types().enums);
        MatchCoverage::new(&self.bindings, catalog, text)
    }

    pub(super) fn require_copy(&mut self, value: &Type) {
        CopyRequirement::new(self.collected.copy_trait, &mut self.unifier)
            .require(value, BoundOrigins::none());
    }

    pub(super) fn argument_passing(&mut self) -> ArgumentPassing<'_> {
        let (tables, unifier, deferred, _) = self.passing_borrows();
        ArgumentPassing::new(tables, unifier, deferred)
    }

    fn reopened_positions(&mut self) -> ReopenedPositions<'_> {
        let (tables, unifier, deferred, _) = self.passing_borrows();
        ReopenedPositions::new(tables, unifier, deferred)
    }

    fn passing_borrows(
        &mut self,
    ) -> (
        PassingTables<'_>,
        &mut Unifier,
        &mut DeferredDecisions,
        &mut Locals,
    ) {
        let tables = PassingTables {
            declarations: &self.declarations,
            bindings: &self.bindings,
            generics: self.generics.params(),
            collected: &self.collected,
            enclosing: self.inferring.innermost(),
        };
        (
            tables,
            &mut self.unifier,
            &mut self.deferred,
            self.scope.locals_mut(),
        )
    }

    pub(super) fn open_collections(&mut self) -> OpenCollections<'_> {
        let (tables, unifier, deferred, _) = self.passing_borrows();
        OpenCollections::new(tables, unifier, deferred)
    }

    pub(super) fn try_conversion(&mut self) -> TryConversion<'_> {
        let (tables, unifier, deferred, _) = self.passing_borrows();
        TryConversion::new(tables, unifier, deferred)
    }

    pub(super) fn recursive_try_warning_report(
        &mut self,
        value: &TypedExpr,
        span: Span,
    ) -> Option<Result<(), Diagnostic>> {
        let facts = &self.collected.checking_facts;
        let warning = RecursiveTryWarning::new(&self.recursive_group, &self.bindings, facts);
        warning.report_once(value, span, &mut self.reported_unknown_try_groups)
    }

    pub(super) fn passing_facts(&self) -> PassingFacts<'_> {
        PassingFacts::new(self.passing_tables(), &self.unifier)
    }

    fn passing_tables(&self) -> PassingTables<'_> {
        PassingTables {
            declarations: &self.declarations,
            bindings: &self.bindings,
            generics: self.generics.params(),
            collected: &self.collected,
            enclosing: self.inferring.innermost(),
        }
    }

    fn signature_names(&self) -> SignatureNames<'_> {
        SignatureNames::new(&self.schemes, &self.component, &self.generics)
    }

    pub(super) fn borrowing_help(&self) -> BorrowedItemsHelp<'_> {
        BorrowedItemsHelp::new(BorrowedItemsSources {
            checking_facts: &self.collected.checking_facts,
            bindings: &self.bindings,
            unifier: &self.unifier,
            rust_types: &self.declarations.types().rust_types,
            display: self.display(),
        })
    }

    pub(super) fn display(&self) -> TypeDisplay<'_> {
        self.passing_tables().display()
    }

    pub(super) fn record_macro_field_read(&mut self, label: &crate::core::FieldLabel, span: Span) {
        let origins = &self.collected.call_origins;
        if let (None, Some(name)) = (origins.macro_name(label.span), origins.macro_name(span)) {
            self.records.macro_field_reads.insert(span, name);
        }
    }

    fn variable_linking(&mut self) -> VariableLinking<'_> {
        VariableLinking::new(&mut self.unifier, &self.declarations.traits().table)
    }

    fn pinnable_variables(&self) -> PinnableVariables<'_> {
        PinnableVariables::new(&self.unifier)
    }

    fn generalization(&mut self, span: Span) -> Generalization<'_> {
        Generalization::new(&mut self.unifier, &mut self.generics, span)
    }

    pub(super) fn generic_declarations(&mut self) -> GenericDeclarations<'_> {
        GenericDeclarations::new(&mut self.generics, &mut self.unifier)
    }

    fn impl_bounds(&mut self) -> ImplBounds<'_> {
        let generics = GenericDeclarations::new(&mut self.generics, &mut self.unifier);
        ImplBounds::new(&mut self.declarations, &self.implied_bounds, generics)
    }

    fn written_type_parts(&mut self) -> (WrittenTypeLowering<'_>, WrittenTypeFacts<'_>) {
        let facts = WrittenTypeFacts {
            bindings: &self.bindings,
            declarations: &self.declarations,
            checking_facts: &self.collected.checking_facts,
            type_arities: &self.collected.type_arities,
        };
        let generics = GenericDeclarations::new(&mut self.generics, &mut self.unifier);
        let records = WrittenTypeRecords {
            projection_check: &mut self.projection_check,
            diagnostics: &mut self.diagnostics,
        };
        let lowering = WrittenTypeLowering::new(facts, generics, records);
        (lowering, facts)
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
        self.diagnostics.extend(problems);
    }

    fn derive_pass(&mut self) -> DerivePass<'_> {
        DerivePass::new(DerivePassSources {
            declarations: &mut self.declarations,
            bindings: &self.bindings,
            generics: &mut self.generics,
            unifier: &mut self.unifier,
            changed_structs: &self.records.changed_structs,
            diagnostics: &mut self.diagnostics,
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
            diagnostics: &mut self.diagnostics,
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
        (&mut self.projection_check, facts)
    }

    pub(super) fn instantiation(&mut self) -> Instantiation<'_> {
        Instantiation::new(&self.generics, &self.implied_bounds, &mut self.unifier)
    }

    fn discharge_obligations(&mut self, pass: ObligationPass) {
        self.recheck_deferred_equalities();
        let obligations = self.unifier.take_obligations();
        for event in self.obligation_solver(pass).discharge_all(obligations) {
            match event {
                SolverEvent::MissingTrait {
                    bound,
                    implementor,
                    span,
                    shown_argument,
                } => {
                    let missing = MissingTrait {
                        bound: &bound,
                        implementor: &implementor,
                        span,
                        shown_argument,
                    };
                    let diagnostic = self.missing_trait_explanation().explain(missing);
                    self.diagnostics.push(diagnostic);
                }
                SolverEvent::StructuralUse {
                    bound,
                    implementor,
                    span,
                } => {
                    StructuralTraitPass::new(self).record_structural_use(&bound, &implementor, span)
                }
                SolverEvent::UnprovenBound {
                    generic,
                    bound,
                    span,
                } => self.report_unproven_bound(generic, bound, span),
            }
        }
    }

    fn obligation_solver(&mut self, pass: ObligationPass) -> ObligationSolver<'_> {
        let state = SolverState {
            unifier: &mut self.unifier,
            implied_bounds: &mut self.implied_bounds,
        };
        let sources = SolverSources {
            declarations: &self.declarations,
            generics: self.generics.params(),
        };
        ObligationSolver::new(state, sources, pass)
    }

    fn check_component(&mut self, members: &[&Definition]) -> Vec<(BindingId, TypedDefinition)> {
        let inferred: Vec<&Definition> = members
            .iter()
            .copied()
            .filter(|member| !self.assign_rust_scheme(member))
            .collect();
        let mut signatures = ComponentSignatures::default();
        for member in &inferred {
            self.prepare_member(member, &mut signatures);
        }
        self.recursive_group = members.iter().map(|member| member.binding).collect();
        let mut typed: Vec<(BindingId, TypedExpr)> = Vec::new();
        for member in &inferred {
            match self.infer_member(member) {
                Ok(value) => typed.push((member.binding, value)),
                Err(diagnostic) => {
                    if let Some(reported) = signatures.unrepeated(member.binding, diagnostic) {
                        self.diagnostics.push(reported);
                    }
                    self.outcomes.fail([member.binding]);
                    let failed = self.generic_declarations().failed_scheme();
                    self.schemes.insert(member.binding, failed);
                }
            }
        }
        let failed_writes = self.open_collections().close();
        self.diagnostics.extend(failed_writes);
        let decided = self.decide_pending_borrows();
        self.reopened_positions().close();
        for (binding, value) in &mut typed {
            decided.patch(value);
            self.borrow_unsized_result(*binding, value);
        }
        self.discharge_obligations(ObligationPass::Deferring);
        let generics: Vec<(BindingId, &TypedExpr)> = typed
            .iter()
            .map(|(binding, value)| (*binding, value))
            .collect();
        self.generalize_component(&generics, signatures.most_params());
        let mut results = Vec::new();
        for (binding, value) in typed {
            let signature = signatures.get(binding);
            let written_result = signature.is_some_and(Self::writes_function_result);
            let scheme = self.finish_scheme(binding, &value, signature);
            self.schemes.insert(binding, scheme.clone());
            let span = members
                .iter()
                .find(|member| member.binding == binding)
                .map_or(value.span, |member| member.span);
            results.push((
                binding,
                TypedDefinition {
                    binding,
                    scheme,
                    value,
                    span,
                    written_result,
                },
            ));
        }
        results.extend(
            members
                .iter()
                .filter_map(|member| self.rust_definition(member)),
        );
        self.component.clear();
        self.recursive_group.clear();
        results
    }

    fn writes_function_result(signature: &Scheme) -> bool {
        matches!(
            &signature.body,
            crate::types::Type::Function(_, _, result)
                if matches!(
                    result.as_ref(),
                    crate::types::Type::Function(kind, _, _) if *kind != crate::core::ClosureKind::Fn
                )
        )
    }

    fn borrow_unsized_result(&mut self, binding: BindingId, value: &mut TypedExpr) {
        let Type::Function(kind, parameters, result) = self.unifier.resolve(&value.ty) else {
            return;
        };
        if !result.is_unsized() {
            return;
        }
        let borrowed = Type::Function(kind, parameters, Box::new(Type::shared(*result)));
        value.ty = borrowed.clone();
        self.component.insert(binding, borrowed);
    }

    fn assign_rust_scheme(&mut self, member: &Definition) -> bool {
        let ExprKind::Leaf(Leaf::Rust(template)) = member.value.kind() else {
            return false;
        };
        let lowered = (self.written_schemes()).lower_declared_template(template, member.binding);
        let lowered = lowered.map(|lowered| lowered.reported_into(&mut self.diagnostics));
        let scheme = lowered.unwrap_or_else(|diagnostic| {
            self.diagnostics.push(diagnostic);
            self.generic_declarations().failed_scheme()
        });
        self.collect_clauses(member.binding, template, &scheme);
        let author = self
            .collected
            .checking_facts
            .template_author(member.binding);
        let name = super::TemplateName::Declared(member.binding, &template.template, author);
        let rust_types = &self.declarations.types().rust_types;
        self.records
            .template_borrows
            .register(name, &scheme, rust_types);
        self.schemes.insert(member.binding, scheme);
        true
    }

    fn collect_clauses(&mut self, binding: BindingId, template: &RustTemplate, scheme: &Scheme) {
        let lowered = template
            .clauses
            .iter()
            .map(|clause| {
                let target = self.clause_target(&clause.target)?;
                Ok((target, Rc::clone(&clause.template)))
            })
            .collect::<Result<Vec<_>, Diagnostic>>();
        match lowered {
            Ok(clauses) => {
                for problem in self.clause_check().problems(scheme, template, &clauses) {
                    self.diagnostics.push(problem);
                }
                self.records.template_clauses.add(binding, clauses);
            }
            Err(diagnostic) => self.diagnostics.push(diagnostic),
        }
    }

    fn clause_target(&mut self, target: &TypeExpr) -> Result<ClauseTarget, Diagnostic> {
        match target.kind() {
            TypeExprKind::Trait(binding) => Ok(ClauseTarget::Trait(Bound::plain(*binding))),
            _ => self
                .written_types()
                .lower_without_generics(target)
                .map(ClauseTarget::Type),
        }
    }

    fn rust_definition(&self, member: &Definition) -> Option<(BindingId, TypedDefinition)> {
        let ExprKind::Leaf(Leaf::Rust(template)) = member.value.kind() else {
            return None;
        };
        let scheme = self.schemes.get(&member.binding)?.clone();
        let value = TypedExpr {
            kind: TypedExprKind::Leaf(TypedLeaf::Rust(template.clone())),
            ty: scheme.body.clone(),
            span: member.value.span(),
        };
        Some((
            member.binding,
            TypedDefinition {
                binding: member.binding,
                scheme,
                value,
                span: member.span,
                written_result: false,
            },
        ))
    }

    fn prepare_member(&mut self, member: &Definition, signatures: &mut ComponentSignatures) {
        if let Some((signature, _)) = self.collected.signatures.get(&member.binding).cloned() {
            let lowered = (self.written_schemes()).lower_signature(&signature, member.binding);
            match lowered.map(|lowered| lowered.reported_into(&mut self.diagnostics)) {
                Ok(scheme) => {
                    if self
                        .declarations
                        .traits()
                        .impl_methods
                        .contains_key(&member.binding)
                    {
                        self.implied_bounds.mark_impl_generics(&scheme.params);
                    }
                    self.component.insert(member.binding, scheme.body.clone());
                    signatures.record_lowered(member.binding, scheme);
                }
                Err(diagnostic) => {
                    signatures.record_refusal(member.binding, &diagnostic);
                    self.diagnostics.push(diagnostic);
                    self.component.insert(member.binding, self.unifier.fresh());
                }
            }
            return;
        }
        if let Some(pinned) = self.pinned.get(&member.binding).cloned() {
            let pinned = self.open_unpinned_parameters(&pinned);
            let reopened = (self.reopened_positions()).reopen_borrowed_copies(pinned, member.span);
            self.component.insert(member.binding, reopened);
            return;
        }
        let shape = self.unwritten_shape(member.value);
        self.component.insert(member.binding, shape);
    }

    fn open_unpinned_parameters(&mut self, pinned: &Type) -> Type {
        let fresh = MentionedGenerics::of(pinned)
            .into_ids()
            .into_iter()
            .map(|generic| (generic, self.unifier.fresh()))
            .collect();
        pinned.substitute(&fresh)
    }

    fn unwritten_shape(&mut self, value: &Expr) -> Type {
        let ExprKind::Fn(lambda) = value.kind() else {
            return self.unifier.fresh();
        };
        let parameters = lambda.params.iter().map(|_| self.unifier.fresh()).collect();
        Type::Function(
            crate::core::ClosureKind::Fn,
            parameters,
            Box::new(self.unifier.fresh()),
        )
    }

    fn infer_member(&mut self, member: &Definition) -> Result<TypedExpr, Diagnostic> {
        self.scope.locals_mut().clear();
        let expected = self.component[&member.binding].clone();
        let context = match self.collected.signatures.get(&member.binding) {
            Some((_, signature)) => MismatchContext::Signature {
                signature: *signature,
            },
            None => MismatchContext::Plain,
        };
        self.infer_against(member.value, &expected, context)
    }

    fn finish_scheme(
        &mut self,
        binding: BindingId,
        value: &TypedExpr,
        signature: Option<&Scheme>,
    ) -> Scheme {
        let inferred = self.unifier.resolve(&self.component[&binding]);
        if let Some(signature) = signature {
            return Scheme {
                lifetimes: signature.lifetimes.clone(),
                params: signature.params.clone(),
                body: inferred,
            };
        }
        if matches!(value.kind, TypedExprKind::Fn(_)) {
            let mut params = self.mentioned_generics(&inferred);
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
        self.monomorphic.push(inferred.clone());
        Scheme::monomorphic(inferred)
    }

    fn generalize_component(&mut self, members: &[(BindingId, &TypedExpr)], start: usize) {
        let Some((_, first)) = members.first() else {
            return;
        };
        let span = first.span;
        let vars = self.component_vars(members);
        self.variable_linking().link(&vars, span);
        self.settle_entry_success(members, span);
        let pinnable = self.pinnable_variables().of(members);
        let inclusions = Rc::clone(self.declarations.traits().table.inclusions());
        let rules = GeneralizationRules::new(
            pinnable,
            self.collected.literals.literal_parameters(),
            inclusions,
        );
        self.generalization(span).generalize(vars, start, &rules);
        self.discharge_obligations(ObligationPass::Deferring);
    }

    fn settle_entry_success(&mut self, members: &[(BindingId, &TypedExpr)], span: Span) {
        let entry = members
            .iter()
            .find(|(binding, _)| Some(*binding) == self.entry_function);
        if let Some(success) = entry.and_then(|(_, value)| self.open_result_success(&value.ty)) {
            self.unifier.unify(&success, &Type::unit(), span).ok();
        }
    }

    fn open_result_success(&self, function: &Type) -> Option<Type> {
        let Type::Function(_, _, result) = self.unifier.resolve(function) else {
            return None;
        };
        let Type::Named(binding, arguments) = *result else {
            return None;
        };
        let [success, _] = arguments.as_slice() else {
            return None;
        };
        let success = self.unifier.shallow(success);
        let open = matches!(success, Type::Var(var) if self.unifier.bounds(var).is_empty());
        (open
            && self
                .declarations
                .types()
                .enums
                .get(binding)?
                .is_result_shaped())
        .then_some(success)
    }

    fn component_vars(&self, members: &[(BindingId, &TypedExpr)]) -> Vec<TypeVar> {
        let candidates = self.generalizable_vars(members);
        if candidates.is_empty() {
            return candidates;
        }
        let excluded = self.monomorphic_vars();
        candidates
            .into_iter()
            .filter(|var| !excluded.contains(var))
            .collect()
    }

    fn generalizable_vars(&self, members: &[(BindingId, &TypedExpr)]) -> Vec<TypeVar> {
        let mut vars = Vec::new();
        for (binding, value) in members {
            if self.generalizes(binding, value) {
                self.add_free_vars(binding, &mut vars);
            }
        }
        vars
    }

    fn generalizes(&self, binding: &BindingId, value: &TypedExpr) -> bool {
        !self.collected.signatures.contains_key(binding)
            && matches!(value.kind, TypedExprKind::Fn(_))
    }

    fn add_free_vars(&self, binding: &BindingId, vars: &mut Vec<TypeVar>) {
        for var in self.free_vars(&self.component[binding]) {
            if !vars.contains(&var) {
                vars.push(var);
            }
        }
        self.read_variables()
            .add_vars(vars, |read| self.free_vars(read));
    }

    fn read_variables(&self) -> super::read_variables::ReadVariables<'_> {
        let fields = self.declarations.traits().rust_paths().field_traits();
        super::read_variables::ReadVariables::new(fields.bindings(), &self.unifier)
    }

    fn mentioned_generics(&self, inferred: &Type) -> Vec<GenericParam> {
        let mut mentioned = MentionedGenerics::of(inferred);
        (self.read_variables()).add_generics(&mut mentioned, |id| self.generics.param(id));
        mentioned
            .into_ids()
            .into_iter()
            .filter_map(|id| self.generics.param(id).cloned())
            .collect()
    }

    pub(super) fn default_literal(&mut self, var: TypeVar, literal: LiteralKind, span: Span) {
        self.generalization(span).default_literal(var, literal);
    }

    pub(super) fn self_plain_bounds(&self, var: TypeVar) -> Vec<Bound> {
        let bounds = TypeVariables::new(&self.unifier).self_plain_bounds(var);
        self.declarations
            .traits()
            .table
            .inclusions()
            .generic_bounds(bounds)
    }

    fn monomorphic_vars(&self) -> FxHashSet<TypeVar> {
        self.monomorphic
            .iter()
            .flat_map(|monomorphic| self.free_vars(monomorphic))
            .collect()
    }

    pub(super) fn free_vars(&self, value: &Type) -> Vec<TypeVar> {
        TypeVariables::new(&self.unifier).free_in(value)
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

    fn report_unproven_bound(&mut self, generic: GenericId, bound: Bound, span: Span) {
        let projections = self.declarations.traits().table.projections();
        if self
            .projection_check
            .has_written_projection_on(generic, bound.binding, projections)
        {
            return;
        }
        let generic_name = self.display().show(&Type::Generic(generic));
        let reported = self
            .declarations
            .traits()
            .table
            .inclusions()
            .innermost(bound.binding);
        let trait_name = self.bindings.get(reported).name();
        let table = &self.declarations.traits().table;
        let read =
            (bound.argument.as_ref()).filter(|_| FieldReadSelection::reads_field(table, &bound));
        let taken = self.signature_names().of(generic);
        let missing = (read.map(|read| self.unifier.resolve(read)))
            .map(|read| MissingRead::of(&read, &self.display(), &taken));
        let problems = FieldBoundProblems::new(trait_name, &generic_name, span);
        let diagnostic = match missing {
            Some(MissingRead::Open(read)) => {
                return self.open_annotations.hold(problems, read, bound.origins);
            }
            Some(known) => problems.missing(&known),
            None => TypeProblems::missing_bound(trait_name, &generic_name, span),
        };
        self.diagnostics
            .push(BoundOriginProblems::annotate(diagnostic, &bound.origins));
    }

    pub(super) fn report_missing_trait(&mut self, bound: &Bound, implementor: &Type, span: Span) {
        let missing = MissingTrait {
            bound,
            implementor,
            span,
            shown_argument: self.literal_settlement().shown_argument(bound),
        };
        let diagnostic = self.missing_trait_explanation().explain(missing);
        self.diagnostics.push(diagnostic);
    }
}

impl TypeChecker {
    pub fn check<Schemes: super::InlineSchemes>(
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
            let mut checker = Self::new::<Schemes>(program.bindings.clone());
            checker.checking = facts.checking();
            checker.records.changed_structs = changed_structs.clone();
            checker.pinned = pinned.clone();
            checker.collected.literals = LiteralState::new(
                literal_defaults.clone(),
                inferred_copies.clone(),
                literal_parameters,
            );
            checker.vector_bases = facts.vector_bases().clone();
            checker.open_annotations = OpenAnnotations::new(Rc::clone(facts.settled_reads()));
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
        self.outcomes = DefinitionOutcomes::new(graph.reach().unreached());
        self.collected
            .checking_facts
            .record_prelude(&program.modules, &program.pending_definitions);
        DeclarationCollection::new(&mut self).collect(&program.modules, graph, facts);
        self.impl_bounds().seed(facts.seeds());
        let mut round = ImplAbsorption::new(self.declarations.traits().impls());
        let mut definitions = self.check_definitions(program.entry.function, graph, &mut round);
        let mut finalizer = super::finalize::Finalizer::new(&mut self);
        for binding in graph.order() {
            if let Some(definition) = definitions.get_mut(&binding) {
                finalizer.definition(definition);
            }
        }
        self.absorb_impls(&round.every_impl(), &definitions, &mut round);
        if let Some(grown) = round.into_rerun() {
            return CheckRound::Grown(RoundGrowth::ImplBounds(grown), self.checking);
        }
        let shared = self.open_annotations.take_requested();
        if !shared.is_empty() {
            return CheckRound::Grown(RoundGrowth::SharedFields(shared), self.checking);
        }
        self.discharge_obligations(ObligationPass::Final);
        self.report_written_projections();
        let open = (self.open_annotations).end_round(&self.unifier, &self.diagnostics);
        self.program_end_checks()
            .check(&program.modules, &definitions);
        let unsettled = self.open_collections().unsettled();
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
            implied_bounds: self.implied_bounds,
            deferred: self.deferred,
            records: self.records,
            diagnostics: self.diagnostics,
            warnings: self.warnings,
            checking: self.checking,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::TypeChecker;
    use crate::core::{BindingArena, FieldLabel, FieldSpelling};
    use crate::expand::{MacroCallLookup, MacroOrigin};
    use crate::source::{SourceId, Span};
    use crate::types::DroppedInlineSchemes;
    use crate::types::macro_origins::MacroOrigins;

    struct MacroCalls;

    impl MacroCalls {
        const MACRO: &str = "read-field";
        const MACRO_CALL: usize = 10;
        const KEY_MACRO_CALL: usize = 20;
        const WRITTEN: usize = 30;

        fn span(start: usize) -> Span {
            Span::new(SourceId::new(0), start..start + 1)
        }
    }

    impl MacroCallLookup for MacroCalls {
        fn introducing_macro(&self, span: Span) -> Option<MacroOrigin> {
            let calls = [Self::MACRO_CALL, Self::KEY_MACRO_CALL].map(Self::span);
            calls.contains(&span).then(|| MacroOrigin {
                name: Rc::from(Self::MACRO),
                defined: Self::span(0),
                call_site: span,
                through_prelude: false,
                in_project: true,
            })
        }

        fn enclosing(&self, _span: Span) -> Option<MacroOrigin> {
            None
        }
    }

    struct FieldReadFixture {
        checker: TypeChecker,
    }

    impl FieldReadFixture {
        fn new() -> Self {
            let mut checker = TypeChecker::new::<DroppedInlineSchemes>(BindingArena::default());
            checker.collected.call_origins = MacroOrigins::new(Rc::new(MacroCalls));
            Self { checker }
        }

        fn read(&mut self, label: usize, read: usize) -> Option<Rc<str>> {
            let label = FieldLabel {
                name: Rc::from("name"),
                span: MacroCalls::span(label),
                spelling: FieldSpelling::Keyword,
            };
            let span = MacroCalls::span(read);
            self.checker.record_macro_field_read(&label, span);
            self.checker.records.macro_field_reads.get(&span).cloned()
        }
    }

    #[test]
    fn a_macro_that_reads_a_written_field_is_recorded() {
        let read = FieldReadFixture::new().read(MacroCalls::WRITTEN, MacroCalls::MACRO_CALL);
        assert_eq!(read.as_deref(), Some(MacroCalls::MACRO));
    }

    #[test]
    fn a_macro_that_reads_a_field_a_macro_names_is_not_recorded() {
        let read = FieldReadFixture::new().read(MacroCalls::KEY_MACRO_CALL, MacroCalls::MACRO_CALL);
        assert!(read.is_none());
    }

    #[test]
    fn a_written_read_is_not_recorded() {
        let read = FieldReadFixture::new().read(MacroCalls::WRITTEN, MacroCalls::WRITTEN);
        assert!(read.is_none());
    }
}
