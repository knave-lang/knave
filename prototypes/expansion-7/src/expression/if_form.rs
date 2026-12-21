use crate::requests::KernelFormKind;
use crate::requests::{ExpressionLowering, Handled};
use crate::syntax::{Diagnostic, Expr, Form};

pub struct IfForm;

impl<C> KernelFormKind<C> for IfForm
where
    for<'f> ExpressionLowering<'f>: Handled<C>,
{
    fn in_expression(form: &Form, context: &mut C) -> Result<Expr, Diagnostic> {
        let [_, condition, then, otherwise] = form.items() else {
            return Err(Diagnostic("if takes three forms".to_string()));
        };
        Ok(Expr::If(
            Box::new(ExpressionLowering(condition).handle(context)?),
            Box::new(ExpressionLowering(then).handle(context)?),
            Box::new(ExpressionLowering(otherwise).handle(context)?),
        ))
    }
}
