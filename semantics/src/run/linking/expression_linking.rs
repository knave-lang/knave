use crate::diagnostic::Diagnostic;
use crate::run::node::Node;
use crate::run::problems::UninterpretedForm;
use crate::source::Span;
use crate::types::{Type, TypedExpr};

pub trait ExpressionLinking {
    fn link(&mut self, expr: &TypedExpr, taken: &Type) -> Result<Node, Diagnostic>;
    fn refused(&self, form: UninterpretedForm, span: Span) -> Diagnostic;
}
