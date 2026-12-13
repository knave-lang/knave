use super::collection_capabilities::{
    CollectedRecords, CollectionReports, DeclarationEntries, DeclarationLowerings,
    DeclarationPasses, ImplementationJudgments,
};
use super::enum_item::EnumItem;
use super::graph::DefinitionGraph;
use super::impl_item::ImplItem;
use super::implementation_verdict::ImplementationVerdict;
use super::reached_traits::ReachedTraits;
use super::round_facts::RoundFacts;
use super::structural::StructuralTraitPass;
use super::traits::UserTrait;
use crate::core::{CoreModule, Item, ItemKind, ModuleId};
use crate::diagnostic::Diagnostic;

pub(super) struct DeclarationCollection<'c, C> {
    context: &'c mut C,
}

impl<'c, C> DeclarationCollection<'c, C>
where
    C: CollectedRecords
        + CollectionReports
        + DeclarationEntries
        + DeclarationLowerings
        + DeclarationPasses
        + ImplementationJudgments,
{
    pub(super) fn new(context: &'c mut C) -> Self {
        Self { context }
    }

    pub(super) fn collect(
        &mut self,
        modules: &[CoreModule],
        graph: &DefinitionGraph,
        facts: &RoundFacts,
    ) {
        self.context.definition_facts().record_type_arities(modules);
        self.context.record_projections(modules);
        let reached = graph.reach().traits();
        self.context
            .definition_facts()
            .record_trait_arguments(modules, reached);
        self.collect_items(modules, reached);
        self.context.share_projections();
        self.context.report_written_projections();
        self.context.plan_boxes();
        self.collect_trait_impls(modules);
        StructuralTraitPass::new(self.context).record_structural_traits(modules);
        self.context.register_derived_traits(modules);
        self.context
            .enter_field_traits(graph.reach().field_bounds(), facts.shared_fields());
        let claims = self.context.trait_claim_check().problems(modules, reached);
        self.context.report_all(claims);
        self.context.record_copy_trait();
        self.context
            .definition_facts()
            .record_definition_facts(graph.definitions());
        self.context
            .record_written_bodies(graph.reach().written_bodies().clone());
        self.context.freeze_declarations();
    }

    fn collect_items(&mut self, modules: &[CoreModule], reached: &ReachedTraits) {
        for module in modules {
            for item in &module.items {
                let collected = if let ItemKind::RustTrait(declaration) = &item.kind {
                    self.context.collect_rust_trait(declaration, reached)
                } else {
                    self.collect_item(module.id, item)
                };
                if let Err(diagnostic) = collected {
                    self.context.report(diagnostic);
                }
            }
        }
    }

    fn collect_item(&mut self, module: ModuleId, item: &Item) -> Result<(), Diagnostic> {
        match &item.kind {
            ItemKind::Def(..) | ItemKind::Signature(..) | ItemKind::Derive(..) => {
                self.collect_value_item(item);
                Ok(())
            }
            ItemKind::MismatchHelp(help) => {
                let row = self
                    .context
                    .type_collector()
                    .collect_mismatch_help(help, item.span)?;
                self.context.add_mismatch_help(row)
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

    fn collect_type_item(&mut self, module: ModuleId, item: &Item) -> Result<(), Diagnostic> {
        let kind = &item.kind;
        if let ItemKind::Struct(binding, params, fields) = kind {
            let collected = self
                .context
                .type_collector()
                .collect_struct(params, fields)?;
            self.context.enter_struct(*binding, collected);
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
                module,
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
