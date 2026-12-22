use crate::core::BindingId;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

pub(super) struct CopySites<'e> {
    found: Vec<(BindingId, &'e Type)>,
}

impl<'e> CopySites<'e> {
    pub(super) fn of(value: &'e TypedExpr) -> Vec<(BindingId, &'e Type)> {
        let mut sites = Self { found: Vec::new() };
        sites.visit(value);
        sites.found
    }

    fn visit(&mut self, expr: &'e TypedExpr) {
        self.found.extend(expr.function_value());
        for child in expr.children() {
            self.visit(child);
        }
    }
}
