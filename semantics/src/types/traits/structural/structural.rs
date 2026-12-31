use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::structural_trait::StructuralTrait;
use super::structural_use_records::StructuralUseRecords;
use super::structural_uses::{ImplBoundUse, StructuralUse};
use crate::core::{BindingId, CoreModule, ItemKind, RustTraitDeclaration};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::declarations::{
    CollectionReports, DeclarationEntries, DeclarationLowerings, TraitDeclarations,
};
use crate::types::discharge_context::DischargeContext;
use crate::types::forms::Bindings;
use crate::types::problems::TypeProblems;
use crate::types::traits::DerivableTraits;
use crate::types::ty::{Bound, Type};
use crate::types::typed::TypedTraitImpl;

pub(in crate::types) struct StructuralTraitPass<'c, C> {
    context: &'c mut C,
}

impl<'c, C> StructuralTraitPass<'c, C> {
    const RECEIVER: &'static str = "self";

    pub(in crate::types) fn new(context: &'c mut C) -> Self {
        Self { context }
    }
}

impl<C> StructuralTraitPass<'_, C>
where
    C: CollectionReports + DeclarationEntries + DeclarationLowerings,
{
    pub(in crate::types) fn record_structural_traits(&mut self, modules: &[CoreModule]) {
        for item in modules.iter().flat_map(|module| &module.items) {
            let ItemKind::RustTrait(declaration) = &item.kind else {
                continue;
            };
            if let Err(diagnostic) = self.record_structural_trait(declaration) {
                self.context.report(diagnostic);
            }
        }
    }

    fn record_structural_trait(
        &mut self,
        declaration: &RustTraitDeclaration,
    ) -> Result<(), Diagnostic> {
        let (Some(clause), Some(method)) = (&declaration.structural, declaration.methods.first())
        else {
            return Ok(());
        };
        let receiver = self
            .context
            .generic_declarations()
            .declare(Self::RECEIVER, Vec::new());
        let scope = FxHashMap::from_iter([(declaration.self_variable, receiver.id)]);
        let Type::Function(_, parameters, result) = self
            .context
            .written_types()
            .lower_type(&method.signature, &scope)?
        else {
            return Ok(());
        };
        let structural = StructuralTrait {
            binding: declaration.binding,
            method: method.binding,
            parameters: parameters.into_iter().skip(1).collect(),
            result: *result,
            clause: clause.clone(),
        };
        self.context.add_structural_trait(structural);
        Ok(())
    }
}

impl<C> StructuralTraitPass<'_, C>
where
    C: Bindings + DischargeContext + StructuralUseRecords,
{
    pub(in crate::types) fn record_structural_use(
        &mut self,
        bound: &Bound,
        implementor: &Type,
        span: Span,
    ) {
        for binding in self.generically_implemented(bound.binding) {
            self.context.record_impl_use(ImplBoundUse {
                bound: Bound {
                    binding,
                    ..bound.clone()
                },
                implementor: implementor.clone(),
            });
        }
        self.record_use(bound.binding, implementor, span);
    }

    fn generically_implemented(&self, trait_binding: BindingId) -> Vec<BindingId> {
        let included = self
            .traits()
            .table
            .inclusions()
            .included_traits(trait_binding);
        std::iter::once(trait_binding)
            .chain(included.iter().copied())
            .filter(|candidate| self.has_generic_program_impl(*candidate))
            .collect()
    }

    fn has_generic_program_impl(&self, trait_binding: BindingId) -> bool {
        self.traits().impls.iter().any(|implementation| {
            implementation.trait_binding == trait_binding && !implementation.params.is_empty()
        })
    }

    fn record_use(&mut self, trait_binding: BindingId, implementor: &Type, span: Span) {
        let Type::Named(head, _) = implementor else {
            return;
        };
        if !DerivableTraits::new(self.traits()).is_structural(trait_binding) {
            return;
        }
        self.report_path_clash(trait_binding, *head, span);
        let used = StructuralUse {
            trait_binding,
            head: *head,
        };
        self.context.record_recursive_group_use(used);
    }

    fn report_path_clash(&mut self, trait_binding: BindingId, head: BindingId, span: Span) {
        let Some((written, path)) = self.written_impl_of_path(trait_binding, head) else {
            return;
        };
        let (written_binding, written_span) = (written.trait_binding, written.implementor_span);
        let path = Rc::clone(path);
        let clash = StructuralUse {
            trait_binding,
            head,
        };
        if !self.context.record_path_clash_and_check_if_first(clash) {
            return;
        }
        let written_trait = self.context.binding_name(written_binding);
        let trait_name = self.context.binding_name(trait_binding);
        let implementor = self.context.shown_name(head);
        let diagnostic = TypeProblems::inferred_impl_clash(
            &implementor,
            &trait_name,
            &written_trait,
            &path,
            span,
            written_span,
        );
        self.context.report(diagnostic);
    }

    fn written_impl_of_path(
        &self,
        trait_binding: BindingId,
        head: BindingId,
    ) -> Option<(&TypedTraitImpl, &Rc<str>)> {
        let paths = &self.traits().rust_paths;
        let path = paths.recorded(trait_binding)?;
        let written = self.traits().impls.iter().find(|implementation| {
            implementation.trait_binding != trait_binding
                && matches!(implementation.implementor, Type::Named(binding, _) if binding == head)
                && paths
                    .recorded(implementation.trait_binding)
                    .is_some_and(|other| other.resolved == path.resolved)
        })?;
        Some((written, &path.written))
    }

    fn traits(&self) -> &TraitDeclarations {
        self.context.trait_declarations()
    }
}

#[cfg(test)]
mod tests {
    use crate::typed_fixtures::TypedSource;

    struct UsesFixture {
        source: TypedSource,
    }

    impl UsesFixture {
        const SOURCE: &str = r#"
            (use kernel rust-trait rust-type)
            (rust-type out "std::fmt::Formatter<'_>")
            (rust-type written "std::fmt::Result")
            (rust-trait octal "std::fmt::Octal"
              (method write-octal (fn ((ref self) (mut out)) written))
              (structural :struct "" :field "" :case "" :part "" :bare "")
              u32)
            (def show-octal (rust "{0}" (where ((a octal)) (fn ((ref a)) unit))))
            (def copied (rust "{0}.clone()" (where ((a clone)) (fn ((ref a)) a))))
            (defstruct mode :owner u32)
            (defn main () (show-octal (->mode 1)) (copied (->mode 2)))"#;

        fn new() -> Self {
            Self {
                source: TypedSource::expand(Self::SOURCE),
            }
        }

        fn recorded_traits(&self) -> Vec<String> {
            let typed = self.source.typed();
            let definitions: Vec<_> = self
                .source
                .program()
                .modules
                .iter()
                .flat_map(|module| module.definitions().map(|(binding, _)| binding))
                .collect();
            typed
                .structural_uses
                .of_definitions(&definitions)
                .into_iter()
                .map(|used| typed.bindings.get(used.trait_binding).name().to_string())
                .collect()
        }
    }

    #[test]
    fn only_a_trait_with_a_generic_program_impl_waits_for_its_bounds() {
        let source = TypedSource::expand(
            r#"
            (use kernel trait)
            (trait describe (describe-it (fn ((ref self)) string)))
            (trait label (label-it (fn ((ref self)) string)))
            (impl describe (vec a) (describe-it (v) (pr-str v)))
            (impl label i64 (label-it (n) (str n)))
            (defn main () (println (describe-it (vec 1)) (label-it 2)))"#,
        );
        assert_eq!(source.typed().structural_uses.impl_uses().len(), 1);
    }

    #[test]
    fn a_structural_trait_records_its_method_parameters_without_the_receiver() {
        let typed = UsesFixture::new().source.typed();
        let octal = typed
            .declarations
            .traits()
            .structural()
            .iter()
            .find(|structural| typed.bindings.get(structural.binding).name() == "octal")
            .expect("octal is structural");
        assert_eq!(octal.parameters.len(), 1);
    }

    #[test]
    fn only_a_structural_trait_records_its_uses() {
        assert_eq!(UsesFixture::new().recorded_traits(), vec!["octal"]);
    }
}
