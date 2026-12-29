use crate::core::{RustTemplate, TypeBinder, TypeExpr, TypeExprKind};

pub(super) struct TemplateSignature<'t> {
    pub(super) binders: &'t [TypeBinder],
    pub(super) parameters: &'t [TypeExpr],
    pub(super) result: &'t TypeExpr,
}

impl<'t> TemplateSignature<'t> {
    pub(super) fn of(template: &'t RustTemplate) -> Option<Self> {
        let (binders, body) = match template.type_expr.kind() {
            TypeExprKind::Where(binders, body) => (binders.as_slice(), body.as_ref()),
            _ => (&[][..], &template.type_expr),
        };
        let TypeExprKind::Function(_, parameters, result) = body.kind() else {
            return None;
        };
        Some(Self {
            binders,
            parameters,
            result,
        })
    }
}
