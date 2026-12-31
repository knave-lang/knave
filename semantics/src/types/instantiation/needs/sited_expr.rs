use super::NeedSite;
use crate::types::instantiation::PassingWriter;
use crate::types::typed::TypedExpr;

#[derive(Clone, Copy)]
pub(in crate::types::instantiation) struct SitedExpr<'e> {
    pub(in crate::types::instantiation) expr: &'e TypedExpr,
    pub(in crate::types::instantiation) site: NeedSite,
}

impl<'e> SitedExpr<'e> {
    pub(in crate::types::instantiation) fn passed_by(
        writer: PassingWriter,
        expr: &'e TypedExpr,
    ) -> Self {
        Self {
            expr,
            site: NeedSite {
                call: expr.span,
                passing_expansion: writer.expansion(),
            },
        }
    }
}
