use crate::requests::TopLevelItem;
use crate::syntax::{BodyItem, Diagnostic, Expr, Form};

pub trait KernelFormKind<C> {
    fn in_expression(form: &Form, _context: &mut C) -> Result<Expr, Diagnostic> {
        Err(Diagnostic(format!(
            "{form:?} is misplaced in an expression"
        )))
    }

    fn in_body(form: &Form, context: &mut C) -> Result<BodyItem, Diagnostic> {
        Self::in_expression(form, context).map(BodyItem::Expr)
    }

    fn at_top_level(_form: &Form, _context: &mut C) -> Result<TopLevelItem<C>, Diagnostic> {
        Ok(TopLevelItem::NotADefinition)
    }
}
