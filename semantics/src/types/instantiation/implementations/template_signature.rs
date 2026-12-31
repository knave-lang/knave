use crate::core::{RustTemplate, TypeBinder, TypeExpr, TypeExprKind};

pub(in crate::types::instantiation) struct TemplateSignature<'t> {
    pub(in crate::types::instantiation) binders: &'t [TypeBinder],
    pub(in crate::types::instantiation) parameters: &'t [TypeExpr],
    pub(in crate::types::instantiation) result: &'t TypeExpr,
}

impl<'t> TemplateSignature<'t> {
    pub(in crate::types::instantiation) fn of(template: &'t RustTemplate) -> Option<Self> {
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
