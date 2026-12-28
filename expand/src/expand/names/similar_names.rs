use std::rc::Rc;

use crate::core::{BindingId, ModuleId, Namespace};
use crate::expand::bindings::Bindings;
use crate::modules::ModuleRegistry;
use crate::reader::Symbol;

pub(super) struct SimilarNames<'t> {
    modules: &'t ModuleRegistry,
    bindings: Bindings<'t>,
    current_module: Option<ModuleId>,
}

impl<'t> SimilarNames<'t> {
    pub(super) fn new(
        modules: &'t ModuleRegistry,
        bindings: Bindings<'t>,
        current_module: Option<ModuleId>,
    ) -> Self {
        Self {
            modules,
            bindings,
            current_module,
        }
    }

    pub(super) fn closest(&self, unknown: &Symbol, namespace: Namespace) -> Option<Rc<str>> {
        let is_public = |name: &str, binding| self.is_public(name, namespace, binding);
        self.bindings
            .closest_visible(unknown, namespace, is_public)
            .map(Rc::from)
    }

    fn is_public(&self, name: &str, namespace: Namespace, binding: BindingId) -> bool {
        match self.bindings.definition_module(binding) {
            Some(module) if Some(module) != self.current_module => {
                self.modules.get(module).exported(name, namespace) == Some(binding)
            }
            _ => true,
        }
    }
}
