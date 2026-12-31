use std::rc::Rc;

use super::TypeChecker;
use crate::core::{BindingId, CopyTrait, CoreModule, TypeExpr};
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::source::Span;
use crate::types::RustType;
use crate::types::collection_capabilities::{
    CollectedRecords, CollectionReports, DeclarationEntries, DeclarationLowerings,
    DeclarationPasses, DeclaredNames, ImplementationJudgments, ProjectionRecords,
    TraitRequirements,
};
use crate::types::declarations::{
    CollectedEnum, CollectedImpl, CollectedRustTrait, CollectedStruct, CollectedTrait, DeclaredRow,
    GenericDeclarations, TraitDeclarationCollector, TypeDeclarationCollector,
};
use crate::types::definition_facts::DefinitionFacts;
use crate::types::definition_signatures::DefinitionSignatures;
use crate::types::fields::DefiningModule;
use crate::types::implementation_check::ImplementationCheck;
use crate::types::implementation_collector::ImplementationCollector;
use crate::types::prelude_maps::PreludeMaps;
use crate::types::projection::ProjectionTable;
use crate::types::projections_builder::ProjectionsBuilder;
use crate::types::reached_traits::ReachedTraits;
use crate::types::trait_claim_check::TraitClaimCheck;
use crate::types::traits::StructuralTrait;
use crate::types::ty::Bound;
use crate::types::written_bodies::WrittenBodies;
use crate::types::written_type_lowering::WrittenTypeLowering;

impl CollectedRecords for TypeChecker {
    fn definition_facts(&mut self) -> DefinitionFacts<'_> {
        TypeChecker::definition_facts(self)
    }

    fn record_type_arities(&mut self, modules: &[CoreModule]) {
        self.collected.type_arities.record(modules);
    }

    fn record_program_rust_types(&mut self, modules: &[CoreModule]) {
        (self.collected.checking_facts.program_rust_types).record(modules);
    }

    fn record_trait_arguments(&mut self, modules: &[CoreModule], reached: &ReachedTraits) {
        (self.collected.checking_facts.trait_arguments).record_written(modules, reached);
    }

    fn record_signature(&mut self, binding: BindingId, signature: (TypeExpr, Span)) {
        self.collected.signatures.insert(binding, signature);
    }

    fn note_trait_argument(&mut self, trait_binding: BindingId) {
        (self.collected.checking_facts.trait_arguments).record(trait_binding);
    }

    fn record_copy_trait(&mut self) {
        let table = &self.declarations.traits().table;
        self.collected.copy_trait = table.with_paths(&[CopyTrait::PATH]).first().copied();
    }
}

impl DeclaredNames for TypeChecker {
    fn declared_name(&self, binding: BindingId) -> String {
        self.bindings.get(binding).name().to_string()
    }
}

impl CollectionReports for TypeChecker {
    fn report(&mut self, diagnostic: Diagnostic) {
        self.reports.diagnostics.push(diagnostic);
    }

    fn report_all(&mut self, diagnostics: Diagnostics) {
        self.reports.diagnostics.extend(diagnostics);
    }

    fn fail_definitions(&mut self, bindings: impl IntoIterator<Item = BindingId>) {
        self.schemes.outcomes.fail(bindings);
    }
}

impl DeclarationEntries for TypeChecker {
    fn enter_struct(&mut self, binding: BindingId, collected: CollectedStruct) {
        let types = self.declarations.builder().types();
        types.enter_struct(binding, collected, &mut self.reports.diagnostics);
    }

    fn enter_private_struct(&mut self, binding: BindingId, module: DefiningModule) {
        (self.declarations.builder().private_structs()).add(binding, module);
    }

    fn enter_enum(&mut self, binding: BindingId, collected: CollectedEnum) {
        let types = self.declarations.builder().types();
        types.enter_enum(binding, collected, &mut self.reports.diagnostics);
    }

    fn add_rust_type(&mut self, binding: BindingId, rust_type: RustType) {
        let types = self.declarations.builder().types();
        types.add_rust_type(binding, rust_type);
    }

    fn record_maps(&mut self, maps: PreludeMaps) {
        self.declarations.builder().types().record_maps(maps);
    }

    fn add_row(&mut self, row: DeclaredRow) -> Result<(), Diagnostic> {
        self.declarations.builder().types().add_row(row)
    }

    fn plan_boxes(&mut self) {
        self.declarations.builder().types().plan_boxes();
    }

    fn enter_trait(&mut self, collected: CollectedTrait) {
        self.declarations.builder().traits().enter_trait(
            collected,
            &mut self.collected.checking_facts.selfless_methods,
            &mut self.collected.synthetic_bindings,
        );
    }

    fn enter_rust_trait(&mut self, collected: CollectedRustTrait) {
        let traits = self.declarations.builder().traits();
        traits.enter_rust_trait(collected, &mut self.collected.synthetic_bindings);
    }

    fn enter_impl(&mut self, collected: CollectedImpl) {
        let traits = self.declarations.builder().traits();
        traits.enter_impl(collected, &mut self.collected.synthetic_bindings);
    }

    fn add_structural_trait(&mut self, structural: StructuralTrait) {
        self.declarations
            .builder()
            .traits()
            .add_structural(structural);
    }

    fn enter_field_traits(&mut self, modules: &[CoreModule]) {
        let fields = self.struct_field_traits().of_shared_fields(modules);
        (self.declarations.builder().traits()).enter_field_traits(fields, &mut self.bindings);
    }

    fn record_written_bodies(&mut self, written: WrittenBodies) {
        self.declarations.builder().record_written_bodies(written);
    }

    fn freeze_declarations(&mut self) {
        self.declarations.freeze();
    }
}

impl DeclarationLowerings for TypeChecker {
    fn type_collector(&mut self) -> TypeDeclarationCollector<'_> {
        TypeChecker::type_collector(self)
    }

    fn trait_collector(&mut self) -> TraitDeclarationCollector<'_> {
        TypeChecker::trait_collector(self)
    }

    fn written_schemes(&mut self) -> DefinitionSignatures<'_> {
        TypeChecker::written_schemes(self)
    }

    fn implementation_collector(&self) -> ImplementationCollector<'_> {
        TypeChecker::implementation_collector(self)
    }

    fn generic_declarations(&mut self) -> GenericDeclarations<'_> {
        TypeChecker::generic_declarations(self)
    }

    fn written_types(&mut self) -> WrittenTypeLowering<'_> {
        TypeChecker::written_types(self)
    }
}

impl ImplementationJudgments for TypeChecker {
    fn implementation_check(&self) -> ImplementationCheck<'_> {
        TypeChecker::implementation_check(self)
    }
}

impl DeclarationPasses for TypeChecker {
    fn report_written_projections(&mut self) {
        TypeChecker::report_written_projections(self);
    }

    fn register_derived_traits(&mut self, modules: &[CoreModule]) {
        self.derive_pass().register(modules);
    }

    fn trait_claim_check(&self) -> TraitClaimCheck<'_> {
        TypeChecker::trait_claim_check(self)
    }
}

impl ProjectionRecords for TypeChecker {
    fn record_projection_arity(&mut self, binding: BindingId) {
        self.collected.type_arities.record_projection(binding);
    }

    fn projections(&mut self) -> ProjectionsBuilder<'_> {
        self.declarations.builder().projections()
    }

    fn declared_projections(&self, trait_binding: BindingId) -> Vec<BindingId> {
        let projections = self.declarations.traits().table.projections();
        projections.declared_by(trait_binding)
    }

    fn adopt_projections(&mut self, projections: Rc<ProjectionTable>) {
        self.unifier.adopt_projections(projections);
    }
}

impl TraitRequirements for TypeChecker {
    fn brings_back(&self, required: &Bound, declared: BindingId) -> bool {
        let table = &self.declarations.traits().table;
        table.brings(required, &|brought| brought.binding == declared)
    }
}
