use crate::requests::KernelFormKind;
use crate::requests::{Handled, ModuleLoading, Source, TopLevelItem};
use crate::state::modules::SourceMap;
use crate::syntax::{Diagnostic, Form};

pub struct UseDefinition;

impl<C> KernelFormKind<C> for UseDefinition
where
    Source<SourceMap>: Handled<C>,
    for<'n> ModuleLoading<'n>: Handled<C>,
{
    fn at_top_level(form: &Form, context: &mut C) -> Result<TopLevelItem<C>, Diagnostic> {
        let [_, Form::Symbol(module)] = form.items() else {
            return Err(Diagnostic("use takes a module name".to_string()));
        };
        if Source::<SourceMap>::new()
            .handle(context)
            .forms(module)
            .is_none()
        {
            return Err(Diagnostic(format!("no module {module} to use")));
        }
        ModuleLoading(module).handle(context)?;
        Ok(TopLevelItem::NotADefinition)
    }
}
