use super::NeedSite;
use crate::types::function_uses::PassingWriter;
use crate::types::typed::TypedExpr;

#[derive(Clone, Copy)]
pub(super) struct SitedExpr<'e> {
    pub(super) expr: &'e TypedExpr,
    pub(super) site: NeedSite,
}

impl<'e> SitedExpr<'e> {
    pub(super) fn passed_by(writer: PassingWriter, expr: &'e TypedExpr) -> Self {
        Self {
            expr,
            site: NeedSite {
                call: expr.span,
                passing_expansion: writer.expansion(),
            },
        }
    }
}
