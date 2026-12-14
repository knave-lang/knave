use crate::requests::KernelFormKind;
use crate::requests::{BodyItemLowering, Handled, TopLevelItem};
use crate::syntax::{BodyItem, Diagnostic, Expr, Form};

pub struct DoForm;

impl DoForm {
    fn block<C>(form: &Form, context: &mut C) -> Result<Vec<BodyItem>, Diagnostic>
    where
        for<'f> BodyItemLowering<'f>: Handled<C>,
    {
        form.items()[1..]
            .iter()
            .map(|item| BodyItemLowering(item).handle(context))
            .collect()
    }
}

impl<C> KernelFormKind<C> for DoForm
where
    for<'f> BodyItemLowering<'f>: Handled<C>,
{
    fn in_expression(form: &Form, context: &mut C) -> Result<Expr, Diagnostic> {
        Ok(Expr::Block(Self::block(form, context)?))
    }

    fn in_body(form: &Form, context: &mut C) -> Result<BodyItem, Diagnostic> {
        Ok(BodyItem::Expr(Expr::Block(Self::block(form, context)?)))
    }

    fn at_top_level(form: &Form, _context: &mut C) -> Result<TopLevelItem<C>, Diagnostic> {
        Ok(TopLevelItem::Spliced(form.items()[1..].to_vec()))
    }
}
