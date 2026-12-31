use rustc_hash::FxHashMap;

use super::collected_records::CollectedRecords;
use super::collection_reports::CollectionReports;
use super::declaration_entries::DeclarationEntries;
use super::declaration_lowerings::DeclarationLowerings;
use super::declaration_passes::DeclarationPasses;
use super::declared_names::DeclaredNames;
use super::implementation_judgments::ImplementationJudgments;
use super::projection_records::ProjectionRecords;
use super::trait_requirements::TraitRequirements;
use crate::core::{
    BindingId, CoreModule, FieldLabel, Item, ItemKind, RustTraitDeclaration, TypeExpr,
};
use crate::diagnostic::Diagnostic;
use crate::types::associated::AssociatedValueCheck;
use crate::types::declarations::{CyclicValues, EnumItem};
use crate::types::fields::DefiningModule;
use crate::types::implementation_verdict::ImplementationVerdict;
use crate::types::impls::ImplItem;
use crate::types::problems::TypeProblems;
use crate::types::program::DefinitionGraph;
use crate::types::reached_traits::ReachedTraits;
use crate::types::structural::StructuralTraitPass;
use crate::types::traits::UserTrait;
use crate::types::ty::Bound;
use crate::types::{LoweredRows, RustTrait};

pub(in crate::types) struct DeclarationCollection<'c, C> {
    context: &'c mut C,
}

impl<'c, C> DeclarationCollection<'c, C>
where
    C: CollectedRecords
        + CollectionReports
        + DeclarationEntries
        + DeclarationLowerings
        + DeclarationPasses
        + DeclaredNames
        + ImplementationJudgments
        + ProjectionRecords
        + TraitRequirements,
{
    pub(in crate::types) fn new(context: &'c mut C) -> Self {
        Self { context }
    }

    pub(in crate::types) fn collect(&mut self, modules: &[CoreModule], graph: &DefinitionGraph) {
        self.refuse_cycles(graph);
        self.context.record_type_arities(modules);
        self.context.record_program_rust_types(modules);
        AssociatedValueCheck::new(self.context).record_projections(modules);
        let reached = graph.reach().traits();
        self.context.record_trait_arguments(modules, reached);
        self.collect_items(modules, reached);
        self.context.record_maps(graph.reach().maps().clone());
        AssociatedValueCheck::new(self.context).share_projections();
        self.context.report_written_projections();
        self.context.plan_boxes();
        self.collect_trait_impls(modules);
        StructuralTraitPass::new(self.context).record_structural_traits(modules);
        self.context.register_derived_traits(modules);
        self.context.enter_field_traits(modules);
        let claims = self.context.trait_claim_check().problems(modules, reached);
        self.context.report_all(claims);
        self.context.record_copy_trait();
        self.context.definition_facts().record(graph.definitions());
        self.context
            .record_written_bodies(graph.reach().written_bodies().clone());
        self.context.freeze_declarations();
    }

    fn refuse_cycles(&mut self, graph: &DefinitionGraph) {
        let cyclic = CyclicValues::of(graph);
        self.context.report_all(cyclic.problems(self.context));
        self.context.fail_definitions(cyclic.members());
    }

    fn collect_items(&mut self, modules: &[CoreModule], reached: &ReachedTraits) {
        for module in modules {
            for item in &module.items {
                let collected = if let ItemKind::RustTrait(declaration) = &item.kind {
                    self.collect_rust_trait(declaration, reached)
                } else {
                    self.collect_item(module, item)
                };
                if let Err(diagnostic) = collected {
                    self.context.report(diagnostic);
                }
            }
        }
    }

    fn collect_rust_trait(
        &mut self,
        declaration: &RustTraitDeclaration,
        reached: &ReachedTraits,
    ) -> Result<(), Diagnostic> {
        let rust_trait = if reached.reaches(declaration.binding) {
            let implementors =
                AssociatedValueCheck::new(self.context).lower_implementors(declaration)?;
            let supertraits = self.acyclic_requirements(declaration)?;
            RustTrait::lowered(declaration, LoweredRows::new(implementors, supertraits))
        } else {
            RustTrait::unreached(declaration)
        };
        let collector = self.context.trait_collector();
        let collected = collector.collect_rust_trait(declaration, rust_trait);
        self.context.enter_rust_trait(collected);
        Ok(())
    }

    fn acyclic_requirements(
        &mut self,
        declaration: &RustTraitDeclaration,
    ) -> Result<Vec<Bound>, Diagnostic> {
        let mut supertraits = Vec::new();
        for required in &declaration.relations.requires {
            let bound = self
                .context
                .written_types()
                .lower_type_bound(&required.bound, &FxHashMap::default())?;
            if self.leads_back(&bound, declaration.binding) {
                let cycle = TypeProblems::requirement_cycle(
                    &self.context.declared_name(declaration.binding),
                    &self.context.declared_name(bound.binding),
                    required.span,
                );
                self.context.report(cycle);
            } else {
                supertraits.push(bound);
            }
        }
        Ok(supertraits)
    }

    fn leads_back(&self, required: &Bound, declared: BindingId) -> bool {
        self.context.brings_back(required, declared)
    }

    fn collect_item(&mut self, module: &CoreModule, item: &Item) -> Result<(), Diagnostic> {
        match &item.kind {
            ItemKind::Def(..) | ItemKind::Signature(..) | ItemKind::Derive(..) => {
                self.collect_value_item(item);
                Ok(())
            }
            ItemKind::MismatchHelp(..) | ItemKind::TextView(..) => {
                let row = self.context.type_collector().collect_row(item)?;
                self.context.add_row(row)
            }
            _ => self.collect_type_item(module, item),
        }
    }

    fn collect_value_item(&mut self, item: &Item) {
        if let ItemKind::Signature(binding, signature) = &item.kind {
            self.context
                .record_signature(*binding, (signature.clone(), item.span));
        }
    }

    fn collect_type_item(&mut self, module: &CoreModule, item: &Item) -> Result<(), Diagnostic> {
        let kind = &item.kind;
        if let ItemKind::Struct(binding, params, fields) = kind {
            let collected = (self.context.type_collector()).collect_struct(params, fields)?;
            self.context.enter_struct(*binding, collected);
            self.enter_privacy(module, *binding, fields);
            return Ok(());
        }
        if let ItemKind::Enum(binding, binders, variants, rust, definer) = kind {
            let collected = self.context.type_collector().collect_enum(EnumItem {
                binding: *binding,
                binders,
                variants,
                rust,
                definer,
            })?;
            self.context.enter_enum(*binding, collected);
            return Ok(());
        }
        if let ItemKind::RustType(declaration) = kind {
            let rust_type = self
                .context
                .type_collector()
                .collect_rust_type(declaration)?;
            self.context.add_rust_type(declaration.binding, rust_type);
            return Ok(());
        }
        if let ItemKind::Trait(
            binding,
            rust_name,
            self_variable,
            supertraits,
            associated,
            methods,
        ) = kind
        {
            return self.collect_user_trait(UserTrait {
                module: module.id,
                binding: *binding,
                rust_name,
                self_variable: *self_variable,
                supertraits,
                associated,
                methods,
            });
        }
        Ok(())
    }

    fn enter_privacy(
        &mut self,
        module: &CoreModule,
        binding: BindingId,
        fields: &[(FieldLabel, TypeExpr)],
    ) {
        if !module.exports().contains(binding) {
            let private_to = DefiningModule::new(module, fields);
            self.context.enter_private_struct(binding, private_to);
        }
    }

    fn collect_user_trait(&mut self, declaration: UserTrait<'_>) -> Result<(), Diagnostic> {
        if declaration.takes_argument() {
            self.context.note_trait_argument(declaration.binding);
        }
        let collected = self
            .context
            .trait_collector()
            .collect_user_trait(declaration)?;
        self.context.enter_trait(collected);
        Ok(())
    }

    fn collect_trait_impls(&mut self, modules: &[CoreModule]) {
        for module in modules {
            for item in &module.items {
                let ItemKind::Impl(trait_binding, implementor, associated, methods) = &item.kind
                else {
                    continue;
                };
                self.collect_trait_impl(ImplItem {
                    module: module.id,
                    trait_binding: *trait_binding,
                    implementor,
                    associated,
                    methods,
                });
            }
        }
    }

    fn collect_trait_impl(&mut self, item: ImplItem<'_>) {
        let lowered = match self
            .context
            .written_schemes()
            .lower_impl_implementor(item.implementor, item.associated)
        {
            Ok(lowered) => lowered,
            Err(diagnostic) => {
                self.context.report(diagnostic);
                self.context
                    .fail_definitions(item.methods.iter().map(|method| method.binding));
                return;
            }
        };
        let verdict = self
            .context
            .implementation_check()
            .verdict(item, lowered.implementor());
        match verdict {
            ImplementationVerdict::Rejected(rejection) => self.context.report(rejection),
            ImplementationVerdict::Accepted(problems) => {
                self.context.report_all(problems);
                let collected = self
                    .context
                    .implementation_collector()
                    .collect(item, lowered);
                self.context.enter_impl(collected);
            }
        }
    }
}
