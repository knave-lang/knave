use super::TemplateSignature;
use crate::core::{BindingId, RustTemplate, TextOrigin, TypeBinder, TypeExpr, TypeExprKind};
use crate::types::ty::Type;

pub(super) struct TemplateBounds<'t> {
    binders: &'t [TypeBinder],
    parameters: &'t [TypeExpr],
}

pub(super) struct MetBound {
    pub(super) trait_binding: BindingId,
    pub(super) implementor: Type,
    pub(super) position: usize,
}

impl<'t> TemplateBounds<'t> {
    pub(super) fn of(template: &'t RustTemplate) -> Option<Self> {
        if template.origin == TextOrigin::Written {
            return None;
        }
        let signature = TemplateSignature::of(template)?;
        Some(Self {
            binders: signature.binders,
            parameters: signature.parameters,
        })
    }

    pub(super) fn traits(&self) -> impl Iterator<Item = BindingId> {
        let bounds = self.binders.iter().flat_map(|binder| &binder.bounds);
        bounds.map(|bound| bound.binding)
    }

    pub(super) fn met_by(&self, passed: &[Type]) -> Vec<MetBound> {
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
