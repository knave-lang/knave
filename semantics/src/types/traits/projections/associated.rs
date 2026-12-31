use super::lowered_associated_value::LoweredAssociatedValue;
use super::projection::AssociatedType;
use crate::core::{BindingId, CoreModule, ItemKind, RustTraitDeclaration, RustTraitImplementor};
use crate::diagnostic::Diagnostic;
use crate::types::declarations::{DeclarationLowerings, DeclaredNames, ProjectionRecords};
use crate::types::discharge_context::DischargeContext;
use crate::types::discharge_rechecks::DischargeRechecks;
use crate::types::forms::{TypeUnification, UnknownResolution};
use crate::types::obligations::Implementor;
use crate::types::problems::TypeProblems;
use crate::types::unification::DeferredEquality;

pub(in crate::types) struct AssociatedValueCheck<'c, C> {
    context: &'c mut C,
}

struct DeclaredProjections {
    trait_name: String,
    bindings: Vec<BindingId>,
}

impl<'c, C> AssociatedValueCheck<'c, C> {
    pub(in crate::types) fn new(context: &'c mut C) -> Self {
        Self { context }
    }
}

impl<C> AssociatedValueCheck<'_, C>
where
    C: DeclarationLowerings + DeclaredNames + ProjectionRecords,
{
    pub(in crate::types) fn record_projections(&mut self, modules: &[CoreModule]) {
        for declaration in Self::rust_traits(modules) {
            for associated in &declaration.associated {
                self.context.record_projection_arity(associated.binding);
                self.context.projections().declare(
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

    pub(in crate::types) fn lower_implementors(
        &mut self,
        declaration: &RustTraitDeclaration,
    ) -> Result<Vec<Implementor>, Diagnostic> {
        let declared = DeclaredProjections {
            trait_name: self.context.declared_name(declaration.binding),
            bindings: self.context.declared_projections(declaration.binding),
        };
        let mut implementors = Vec::new();
        for entry in declaration.implementors.get() {
            let (implementor, values) = self
                .context
                .written_schemes()
                .lower_implementor(entry, &declared.trait_name)?;
            self.check_associated_values(&declared, entry, &values)?;
            let projections = self.context.projections();
            projections.add_rules(&implementor, values);
            implementors.push(implementor);
        }
        Ok(implementors)
    }

    fn check_associated_values(
        &self,
        declared: &DeclaredProjections,
        entry: &RustTraitImplementor,
        values: &[LoweredAssociatedValue],
    ) -> Result<(), Diagnostic> {
        let trait_name = &declared.trait_name;
        if let Some(undeclared) = values
            .iter()
            .find(|value| !declared.bindings.contains(&value.projection))
        {
            return Err(TypeProblems::undeclared_associated_value(
                trait_name,
                &self.context.declared_name(undeclared.projection),
                undeclared.span,
            ));
        }
        match declared
            .bindings
            .iter()
            .find(|projection| !values.iter().any(|value| value.projection == **projection))
        {
            Some(missing) => Err(TypeProblems::missing_associated_value(
                trait_name,
                &self.context.declared_name(*missing),
                entry.implementor.span(),
            )),
            None => Ok(()),
        }
    }

    pub(in crate::types) fn share_projections(&mut self) {
        let projections = self.context.projections().share();
        self.context.adopt_projections(projections);
    }
}

impl<C> AssociatedValueCheck<'_, C>
where
    C: DischargeContext + DischargeRechecks + TypeUnification + UnknownResolution,
{
    pub(in crate::types) fn recheck_deferred_equalities(&mut self) {
        for deferred in self.context.take_deferred_equalities() {
            if let Err(diagnostic) = self.recheck_deferred_equality(&deferred) {
                self.context.report(diagnostic);
            }
        }
    }

    fn recheck_deferred_equality(&mut self, deferred: &DeferredEquality) -> Result<(), Diagnostic> {
        self.context
            .unify(&deferred.other, &deferred.projected, deferred.span)
            .map_err(|_| {
                let other = self.context.resolve(&deferred.other);
                let projected = self.context.resolve(&deferred.projected);
                self.context
                    .plain_mismatch(&other, &projected, deferred.span)
            })
    }
}
