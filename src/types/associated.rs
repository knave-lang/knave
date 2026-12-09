use rustc_hash::FxHashMap;

use super::checker::TypeChecker;
use super::declarations::CollectedRustTrait;
use super::lowered_associated_value::LoweredAssociatedValue;
use super::obligations::Implementor;
use super::problems::{MismatchContext, TypeProblems};
use super::projection::AssociatedType;
use super::reached_traits::ReachedTraits;
use super::ty::Bound;
use super::unifier::DeferredEquality;
use super::{LoweredRows, RustTrait};
use crate::core::{BindingId, CoreModule, ItemKind, RustTraitDeclaration, RustTraitImplementor};
use crate::diagnostic::Diagnostic;

impl TypeChecker {
    const PROJECTION_ARITY: usize = 1;

    pub(super) fn record_projections(&mut self, modules: &[CoreModule]) {
        for declaration in Self::rust_traits(modules) {
            for associated in &declaration.associated {
                self.type_arities
                    .insert(associated.binding, Self::PROJECTION_ARITY);
                self.declarations.builder().projections().declare(
                    associated.binding,
                    AssociatedType {
                        trait_binding: declaration.binding,
                        parameter: associated.parameter.clone(),
                        rust_name: associated.rust_name.clone(),
                    },
                );
            }
        }
    }

    fn rust_traits(modules: &[CoreModule]) -> impl Iterator<Item = &RustTraitDeclaration> {
        modules
            .iter()
            .flat_map(|module| &module.items)
            .filter_map(|item| match &item.kind {
                ItemKind::RustTrait(declaration) => Some(declaration),
                _ => None,
            })
    }

    pub(super) fn collect_rust_trait(
        &mut self,
        declaration: &RustTraitDeclaration,
        reached: &ReachedTraits,
    ) -> Result<(), Diagnostic> {
        let rust_trait = if reached.reaches(declaration.binding) {
            let implementors = self.lower_rust_trait_implementors(declaration)?;
            let supertraits = self.acyclic_requirements(declaration)?;
            RustTrait::lowered(declaration, LoweredRows::new(implementors, supertraits))
        } else {
            RustTrait::unreached(declaration)
        };
        let collected = CollectedRustTrait::new(declaration, rust_trait);
        let traits = self.declarations.builder().traits();
        traits.enter_rust_trait(collected, &mut self.synthetic_bindings);
        Ok(())
    }

    fn lower_rust_trait_implementors(
        &mut self,
        declaration: &RustTraitDeclaration,
    ) -> Result<Vec<Implementor>, Diagnostic> {
        let trait_name = self.bindings.get(declaration.binding).name().to_string();
        let declared = self
            .declarations
            .traits()
            .table
            .projections()
            .declared_by(declaration.binding);
        let mut implementors = Vec::new();
        for entry in declaration.implementors.get() {
            let (implementor, values) = self
                .written_schemes()
                .lower_implementor(entry, &trait_name)?;
            self.check_associated_values(declaration.binding, &declared, entry, &values)?;
            let projections = self.declarations.builder().projections();
            projections.add_rules(&implementor, values);
            implementors.push(implementor);
        }
        Ok(implementors)
    }

    fn acyclic_requirements(
        &mut self,
        declaration: &RustTraitDeclaration,
    ) -> Result<Vec<Bound>, Diagnostic> {
        let mut supertraits = Vec::new();
        for required in &declaration.relations.requires {
            let bound = self
                .written_types()
                .lower_type_bound(&required.bound, &FxHashMap::default())?;
            if self.leads_back(&bound, declaration.binding) {
                self.diagnostics.push(TypeProblems::requirement_cycle(
                    self.bindings.get(declaration.binding).name(),
                    self.bindings.get(bound.binding).name(),
                    required.span,
                ));
            } else {
                supertraits.push(bound);
            }
        }
        Ok(supertraits)
    }

    fn leads_back(&self, required: &Bound, declared: BindingId) -> bool {
        self.declarations
            .traits()
            .table
            .brings(required, &|brought| brought.binding == declared)
    }

    fn check_associated_values(
        &self,
        trait_binding: BindingId,
        declared: &[BindingId],
        entry: &RustTraitImplementor,
        values: &[LoweredAssociatedValue],
    ) -> Result<(), Diagnostic> {
        let trait_name = self.bindings.get(trait_binding).name();
        if let Some(undeclared) = values
            .iter()
            .find(|value| !declared.contains(&value.projection))
        {
            return Err(TypeProblems::undeclared_associated_value(
                trait_name,
                self.bindings.get(undeclared.projection).name(),
                undeclared.span,
            ));
        }
        match declared
            .iter()
            .find(|projection| !values.iter().any(|value| value.projection == **projection))
        {
            Some(missing) => Err(TypeProblems::missing_associated_value(
                trait_name,
                self.bindings.get(*missing).name(),
                entry.implementor.span(),
            )),
            None => Ok(()),
        }
    }

    pub(super) fn share_projections(&mut self) {
        let projections = self.declarations.builder().projections().share();
        self.unifier.adopt_projections(projections);
    }

    pub(super) fn recheck_deferred_equalities(&mut self) {
        for deferred in self.unifier.take_deferred() {
            if let Err(diagnostic) = self.recheck_deferred_equality(&deferred) {
                self.diagnostics.push(diagnostic);
            }
        }
    }

    fn recheck_deferred_equality(&mut self, deferred: &DeferredEquality) -> Result<(), Diagnostic> {
        self.unifier
            .unify(&deferred.other, &deferred.projected, deferred.span)
            .map_err(|_| {
                let other = self.unifier.resolve(&deferred.other);
                let projected = self.unifier.resolve(&deferred.projected);
                let unification = self.unification();
                TypeProblems::mismatch(
                    &unification.describe(&other),
                    &unification.describe(&projected),
                    deferred.span,
                    MismatchContext::Plain,
                )
            })
    }
}
