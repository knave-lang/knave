use crate::core::{BindingArena, ModuleId};
use crate::modules::ModuleScopes;
use crate::scope::LoggedUse;

pub(in crate::expand) struct OutsideNames<'t> {
    pub(in crate::expand) bindings: &'t BindingArena,
    pub(in crate::expand) module: ModuleId,
    pub(in crate::expand) scopes: ModuleScopes,
}

impl<'t> OutsideNames<'t> {
    pub(super) fn name_of(&self, used: &LoggedUse) -> Option<&'t str> {
        let binding = self.bindings.get(used.binding);
        let kind = binding.kind();
        let is_outside = kind.is_importable() && kind.defining_module() != Some(self.module);
        let is_seen_from_the_module = used.bound_in.contains(self.scopes.base());
        (is_outside && is_seen_from_the_module).then(|| binding.name())
    }
}
