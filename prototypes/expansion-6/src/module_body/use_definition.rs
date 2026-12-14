use crate::expression::KernelFormKind;
use crate::requests::{Handled, ModuleLoading, TopLevelItem};
use crate::syntax::{Diagnostic, Form};

pub struct UseDefinition;

impl<C> KernelFormKind<C> for UseDefinition
where
    for<'n> ModuleLoading<'n>: Handled<C>,
{
    fn at_top_level(form: &Form, context: &mut C) -> Result<TopLevelItem<C>, Diagnostic> {
        let [_, Form::Symbol(module)] = form.items() else {
            return Err(Diagnostic("use takes a module name".to_string()));
        };
        ModuleLoading(module).handle(context)?;
        Ok(TopLevelItem::NotADefinition)
    }
}
