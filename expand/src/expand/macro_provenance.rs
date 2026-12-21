use super::loaded_text_modules::LoadedTextModules;
use super::macro_home::MacroHome;
use super::macro_origin::MacroOrigin;
use crate::core::{BindingArena, BindingId, BindingKind, ModulePath};
use crate::modules::{ModuleOrigin, ModuleRegistry, ModuleSources};
use crate::source::Span;

pub(super) struct MacroProvenance<'e> {
    bindings: &'e BindingArena,
    modules: &'e ModuleRegistry,
    text_modules: &'e LoadedTextModules,
}

impl<'e> MacroProvenance<'e> {
    pub fn new(
        bindings: &'e BindingArena,
        modules: &'e ModuleRegistry,
        text_modules: &'e LoadedTextModules,
    ) -> Self {
        Self {
            bindings,
            modules,
            text_modules,
        }
    }

    pub fn home(&self, binding: BindingId) -> MacroHome {
        match self.module_of(binding) {
            Some(path) if ModuleSources::is_prelude(path) => MacroHome::Prelude,
            Some(path) if self.is_project_module(path) => {
                MacroHome::Program(self.bindings.get(binding).shared_name())
            }
            _ => MacroHome::Elsewhere,
        }
    }

    pub fn origin(&self, binding: BindingId, call_site: Span) -> MacroOrigin {
        let info = self.bindings.get(binding);
        MacroOrigin {
            name: info.shared_name(),
            defined: info.span().unwrap_or(call_site),
            call_site,
            through_prelude: self
                .module_of(binding)
                .is_some_and(ModuleSources::is_prelude),
        }
    }

    fn is_project_module(&self, path: &ModulePath) -> bool {
        let library = self.text_modules.owner_of(path);
        ModuleOrigin::new(path, library.as_deref()).is_project()
    }

    fn module_of(&self, binding: BindingId) -> Option<&'e ModulePath> {
        match self.bindings.get(binding).kind() {
            BindingKind::Macro(module) => Some(self.modules.get(module).path()),
            _ => None,
        }
    }
}
