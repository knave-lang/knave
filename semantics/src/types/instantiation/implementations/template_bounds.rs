use super::TemplateSignature;
use crate::core::{BindingId, RustTemplate, TypeBinder, TypeExpr, TypeExprKind};
use crate::types::ty::Type;

pub(in crate::types::instantiation) struct TemplateBounds<'t> {
    binders: &'t [TypeBinder],
    parameters: &'t [TypeExpr],
}

pub(in crate::types::instantiation) struct MetBound {
    pub(in crate::types::instantiation) trait_binding: BindingId,
    pub(in crate::types::instantiation) implementor: Type,
    pub(in crate::types::instantiation) position: usize,
}

impl<'t> TemplateBounds<'t> {
    pub(in crate::types::instantiation) fn of(template: &'t RustTemplate) -> Option<Self> {
        let signature = TemplateSignature::of(template)?;
        Some(Self {
            binders: signature.binders,
            parameters: signature.parameters,
        })
    }

    pub(in crate::types::instantiation) fn traits(&self) -> impl Iterator<Item = BindingId> {
        let bounds = self.binders.iter().flat_map(|binder| &binder.bounds);
        bounds.map(|bound| bound.binding)
    }

    pub(in crate::types::instantiation) fn met_by(&self, passed: &[Type]) -> Vec<MetBound> {
        let binders = self.binders.iter();
        binders
            .flat_map(|binder| self.met_for(binder, passed))
            .collect()
    }

    fn met_for(&self, binder: &TypeBinder, passed: &[Type]) -> Vec<MetBound> {
        let mut parameters = self.parameters.iter().zip(passed).enumerate();
        let filled = parameters.find_map(|(position, (written, passed))| {
            Some((position, Self::filling(written, passed, binder.variable)?))
        });
        let Some((position, implementor)) = filled else {
            return Vec::new();
        };
        let bounds = binder.bounds.iter();
        bounds
            .map(|bound| MetBound {
                trait_binding: bound.binding,
                implementor: implementor.clone(),
                position,
            })
            .collect()
    }

    fn filling<'p>(written: &TypeExpr, passed: &'p Type, variable: BindingId) -> Option<&'p Type> {
        if matches!(written.kind(), TypeExprKind::Named(binding, _) if *binding == variable) {
            return Some(passed);
        }
        (written.parts().into_iter())
            .zip(passed.parts())
            .find_map(|(written, passed)| Self::filling(written, passed, variable))
    }
}
