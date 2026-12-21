use crate::requests::{ExpressionLowering, Handled, MacroApplication, TypeLowering};
use crate::state::bindings::Binding;
use crate::syntax::{Diagnostic, Expr, Form};
use crate::views::NameResolution;

pub struct CallForm<'f> {
    form: &'f Form,
}

impl<'f> CallForm<'f> {
    pub fn new(form: &'f Form) -> Self {
        Self { form }
    }

    pub fn lower<C>(self, context: &mut C) -> Result<Expr, Diagnostic>
    where
        NameResolution: Handled<C>,
        for<'a> MacroApplication<'a>: Handled<C>,
        for<'a> ExpressionLowering<'a>: Handled<C>,
        for<'a> TypeLowering<'a>: Handled<C>,
    {
        let head = self.form.head().unwrap_or_default();
        if head == "the" {
            return TypeLowering(&self.form.items()[1]).handle(context);
        }
        let binding = NameResolution.handle(context).resolve(head);
        match binding {
            Some(Binding::Macro(_)) => {
                let expansion = MacroApplication(self.form).handle(context)?;
                ExpressionLowering(&expansion).handle(context)
            }
            Some(Binding::Global(name)) => {
                let arguments = self.form.items()[1..]
                    .iter()
                    .map(|argument| ExpressionLowering(argument).handle(context))
                    .collect::<Result<_, _>>()?;
                Ok(Expr::Call(Box::new(Expr::Global(name)), arguments))
            }
            None => Err(Diagnostic(format!("{head} is unbound"))),
        }
    }
}
