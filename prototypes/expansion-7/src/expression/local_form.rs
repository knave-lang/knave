use crate::requests::KernelFormKind;
use crate::requests::{ExpressionLowering, Handled};
use crate::syntax::{BodyItem, Diagnostic, Form};

pub struct LocalForm;

impl<C> KernelFormKind<C> for LocalForm
where
    for<'f> ExpressionLowering<'f>: Handled<C>,
{
    fn in_body(form: &Form, context: &mut C) -> Result<BodyItem, Diagnostic> {
        let [_, Form::Symbol(name), value] = form.items() else {
            return Err(Diagnostic("local takes a name and a value".to_string()));
        };
        Ok(BodyItem::Let(
            name.clone(),
            ExpressionLowering(value).handle(context)?,
        ))
    }
}
