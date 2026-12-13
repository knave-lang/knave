use crate::diagnostic::Diagnostic;
use crate::types::typed::TypedExpr;

pub(in crate::types) trait TextViewing {
    fn viewed_text(&mut self, value: TypedExpr) -> Result<TypedExpr, Diagnostic>;
}
