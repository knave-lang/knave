use super::NeedSite;
use crate::types::typed::TypedExpr;

#[derive(Clone, Copy)]
pub(super) struct SitedExpr<'e> {
    pub(super) expr: &'e TypedExpr,
    pub(super) site: NeedSite,
}
