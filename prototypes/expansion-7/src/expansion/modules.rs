use super::Expansion;
use crate::module_body::ModuleBody;
use crate::requests::{Current, Handled, ModuleLoading, ScopeChange};
use crate::syntax::Diagnostic;

impl<'s> Handled<Expansion<'s>> for ModuleLoading<'_> {
    fn handle(self, expansion: &mut Expansion<'s>) -> Result<(), Diagnostic> {
        let module = self.0;
        if !expansion.modules.registry.starts_loading(module) {
            return Ok(());
        }
        let Some(forms) = expansion.modules.sources.forms(module) else {
            return Err(Diagnostic(format!("no module {module}")));
        };
        let inner = Current.handle(expansion).in_module(module);
        let definitions = inner.within(expansion, |expansion| {
            ModuleBody::new(forms).expand(expansion)
        })?;
        expansion.modules.registry.record(definitions);
        Ok(())
    }
}
