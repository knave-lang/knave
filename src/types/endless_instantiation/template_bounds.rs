use crate::core::{BindingId, RustTemplate, TypeBinder, TypeExpr, TypeExprKind};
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
        let TypeExprKind::Where(binders, body) = template.type_expr.kind() else {
            return None;
        };
        let TypeExprKind::Function(_, parameters, _) = body.kind() else {
            return None;
        };
        Some(Self {
            binders,
            parameters,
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
