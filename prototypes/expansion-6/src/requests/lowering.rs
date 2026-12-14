use super::Request;
use crate::syntax::{BodyItem, Diagnostic, Expr, Form};

pub struct ExpressionLowering<'f>(pub &'f Form);

impl Request for ExpressionLowering<'_> {
    type Answer<'a> = Result<Expr, Diagnostic>;
}

pub struct BodyItemLowering<'f>(pub &'f Form);

impl Request for BodyItemLowering<'_> {
    type Answer<'a> = Result<BodyItem, Diagnostic>;
}

pub struct TypeLowering<'f>(pub &'f Form);

impl Request for TypeLowering<'_> {
    type Answer<'a> = Result<Expr, Diagnostic>;
}
