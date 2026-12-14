use super::passing::PassingTables;
use super::problems::TypeProblems;
use super::reached_traits::{ReachedDeclaration, ReachedTraits};
use super::traits::SupertraitCheck;
use super::unifier::Unifier;
use crate::core::{CoreModule, DefinitionForm, KernelForm, StructDerives, TypeExpr, TypeExprKind};
use crate::diagnostic::Diagnostics;

pub(super) struct TraitClaimCheck<'a> {
    tables: PassingTables<'a>,
    unifier: &'a Unifier,
}

impl<'a> TraitClaimCheck<'a> {
    pub(super) fn new(tables: PassingTables<'a>, unifier: &'a Unifier) -> Self {
        Self { tables, unifier }
    }

    pub(super) fn problems(&self, modules: &[CoreModule], reached: &ReachedTraits) -> Diagnostics {
        let mut problems = self.missing_supertraits();
        problems.extend(self.claims_on_structs(modules, reached));
        problems
    }

    fn missing_supertraits(&self) -> Diagnostics {
        let check =
            SupertraitCheck::new(self.tables.declarations, self.tables.bindings, self.unifier);
        check.missing(&self.tables.display())
    }

    fn claims_on_structs(&self, modules: &[CoreModule], reached: &ReachedTraits) -> Diagnostics {
        let mut problems = Diagnostics::default();
        for ReachedDeclaration { span, declaration } in reached.declarations(modules) {
            let trait_binding = &declaration.binding;
            let path = &declaration.path;
            for implementor in declaration.implementors.get() {
                let implementor = Self::implemented_type(&implementor.implementor);
                let TypeExprKind::Named(binding, _) = implementor.kind() else {
                    continue;
                };
                let Some(definition) = self.tables.declarations.types().structs.get(*binding)
                else {
                    continue;
                };
                if definition
                    .derives
                    .iter()
                    .any(|derived| *derived == StructDerives::derive_name(path))
                {
                    continue;
                }
                let struct_name = self.tables.bindings.get(*binding).name().to_string();
                let trait_name = self.tables.bindings.get(*trait_binding).name().to_string();
                let definer = self.tables.collected.call_origins.macro_name(span);
                problems.push(TypeProblems::trait_claim_on_struct(
                    definer
                        .as_deref()
                        .unwrap_or(KernelForm::Definition(DefinitionForm::RustTrait).name()),
                    &struct_name,
                    &trait_name,
                    implementor.span(),
                ));
            }
        }
        problems
    }

    fn implemented_type(implementor: &TypeExpr) -> &TypeExpr {
        match implementor.kind() {
            TypeExprKind::With(body, _) => body,
            TypeExprKind::Where(_, inner) => Self::implemented_type(inner),
            _ => implementor,
        }
    }
}
