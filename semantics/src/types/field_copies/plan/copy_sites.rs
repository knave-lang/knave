use crate::core::BindingId;
use crate::source::Span;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

pub(in crate::types::field_copies) struct UsedFunction<'e> {
    pub(in crate::types::field_copies) function: BindingId,
    pub(in crate::types::field_copies) ty: &'e Type,
    pub(in crate::types::field_copies) span: Span,
}

pub(in crate::types::field_copies) struct CopySites<'e> {
    found: Vec<UsedFunction<'e>>,
}

impl<'e> CopySites<'e> {
    pub(in crate::types::field_copies) fn of(value: &'e TypedExpr) -> Vec<UsedFunction<'e>> {
        let mut sites = Self { found: Vec::new() };
        sites.visit(value);
        sites.found
    }

    fn visit(&mut self, expr: &'e TypedExpr) {
        if let Some(named) = expr.function_value() {
            self.found.push(UsedFunction {
                function: named.binding,
                ty: named.ty,
                span: expr.span,
            });
            return;
        }
        for child in expr.children() {
            self.visit(child);
        }
    }
}
