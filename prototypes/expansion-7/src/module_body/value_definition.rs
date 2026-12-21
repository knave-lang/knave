use crate::requests::{
    DeclaredDefinition, ExpressionLowering, Handled, KernelFormKind, NameDefinition, TopLevelItem,
};
use crate::syntax::{Diagnostic, Expr, Form};

pub struct ValueDefinition {
    name: String,
    value: Form,
}

impl<C> KernelFormKind<C> for ValueDefinition
where
    for<'n> NameDefinition<'n>: Handled<C>,
    for<'f> ExpressionLowering<'f>: Handled<C>,
{
    fn at_top_level(form: &Form, context: &mut C) -> Result<TopLevelItem<C>, Diagnostic> {
        let [_, Form::Symbol(name), value] = form.items() else {
            return Err(Diagnostic("def takes a name and a value".to_string()));
        };
        NameDefinition(name).handle(context);
        Ok(TopLevelItem::Declared(Box::new(Self {
            name: name.clone(),
            value: value.clone(),
        })))
    }
}

impl<C> DeclaredDefinition<C> for ValueDefinition
where
    for<'f> ExpressionLowering<'f>: Handled<C>,
{
    fn lower(self: Box<Self>, context: &mut C) -> Result<(String, Expr), Diagnostic> {
        Ok((self.name, ExpressionLowering(&self.value).handle(context)?))
    }
}
