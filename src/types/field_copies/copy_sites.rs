use crate::core::BindingId;
use crate::source::Span;
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedExprKind};

pub(super) struct UsedFunction<'e> {
    pub(super) function: BindingId,
    pub(super) ty: &'e Type,
    pub(super) span: Span,
}

pub(super) struct CopySites<'e> {
    found: Vec<UsedFunction<'e>>,
}

impl<'e> CopySites<'e> {
    pub(super) fn of(value: &'e TypedExpr) -> Vec<UsedFunction<'e>> {
        let mut sites = Self { found: Vec::new() };
        sites.visit(value);
        sites.found
    }

    fn visit(&mut self, expr: &'e TypedExpr) {
        let used = expr.function_value();
        self.found.extend(used.map(|(function, ty)| UsedFunction {
            function,
            ty,
            span: expr.span,
        }));
        let is_wrapper = used.is_some() && matches!(expr.kind, TypedExprKind::Fn(_));
        if !is_wrapper {
            for child in expr.children() {
                self.visit(child);
            }
        }
    }
}
