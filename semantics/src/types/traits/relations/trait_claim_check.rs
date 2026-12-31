use super::program_type::ProgramType;
use super::reached_traits::{ReachedDeclaration, ReachedTraits};
use super::supertrait_check::SupertraitCheck;
use super::trait_claim_problems::TraitClaimProblems;
use crate::core::{CoreModule, DefinitionForm, KernelForm, StructDerives, TypeExpr, TypeExprKind};
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::modules::ModuleSources;
use crate::types::passing::PassingTables;
use crate::types::ty::NameDisplay;
use crate::types::unification::Unifier;

pub(in crate::types) struct TraitClaimCheck<'a> {
    tables: PassingTables<'a>,
    unifier: &'a Unifier,
}

impl<'a> TraitClaimCheck<'a> {
    pub(in crate::types) fn new(tables: PassingTables<'a>, unifier: &'a Unifier) -> Self {
        Self { tables, unifier }
    }

    pub(in crate::types) fn problems(
        &self,
        modules: &[CoreModule],
        reached: &ReachedTraits,
    ) -> Diagnostics {
        let mut problems = self.missing_supertraits();
        problems.extend(self.claims_on_program_types(modules, reached));
        problems
    }

    fn missing_supertraits(&self) -> Diagnostics {
        let check =
            SupertraitCheck::new(self.tables.declarations, self.tables.bindings, self.unifier);
        check.missing(&self.tables.display())
    }

    fn claims_on_program_types(
        &self,
        modules: &[CoreModule],
        reached: &ReachedTraits,
    ) -> Diagnostics {
        let written_modules = modules
            .iter()
            .filter(|module| !ModuleSources::is_prelude(&module.path));
        reached
            .declarations(written_modules)
            .flat_map(|reached| self.unmet_claims(reached))
            .collect()
    }

    fn unmet_claims(&self, reached: ReachedDeclaration<'_>) -> Vec<Diagnostic> {
        let ReachedDeclaration { span, declaration } = reached;
        let trait_name = self.tables.bindings.get(declaration.binding).name();
        let derive_name = StructDerives::derive_name(&declaration.path);
        let definer = self.tables.collected.call_origins.macro_name(span);
        let problems = TraitClaimProblems::new(
            definer
                .as_deref()
                .unwrap_or(KernelForm::Definition(DefinitionForm::RustTrait).name()),
            trait_name,
        );
        let implementors = declaration.implementors.get().iter();
        implementors
            .map(|row| Self::implemented_type(&row.implementor))
            .filter_map(|implementor| {
                let types = self.tables.declarations.types();
                let claimed = ProgramType::first_without_derive(implementor, types, derive_name)?;
                Some(self.unmet_claim(&problems, implementor, &claimed))
            })
            .collect()
    }

    fn unmet_claim(
        &self,
        problems: &TraitClaimProblems<'_>,
        implementor: &TypeExpr,
        claimed: &ProgramType<'_>,
    ) -> Diagnostic {
        let name = &NameDisplay::new(self.tables.bindings).show(claimed.binding());
        if claimed.is_all_of(implementor) {
            problems.on_program_type(name, claimed.form(), claimed.span())
        } else {
            problems.inside_another_type(name, claimed.form(), claimed.span())
        }
    }

    fn implemented_type(implementor: &TypeExpr) -> &TypeExpr {
        match implementor.kind() {
            TypeExprKind::With(body, _) => body,
            TypeExprKind::Where(_, inner) => Self::implemented_type(inner),
            _ => implementor,
        }
    }
}
