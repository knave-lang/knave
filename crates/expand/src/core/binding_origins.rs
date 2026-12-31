use rustc_hash::FxHashMap;

use super::{BinderOrigin, BindingId, ModuleId, ModulePath, ModulePaths};

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct BindingOrigins {
    rarer: FxHashMap<BindingId, BinderOrigin>,
    answering_macros: FxHashMap<BindingId, BindingId>,
    #[serde(skip)]
    module_paths: ModulePaths,
}

impl BindingOrigins {
    pub fn of(&self, binding: BindingId) -> BinderOrigin {
        self.rarer.get(&binding).copied().unwrap_or_default()
    }

    pub(super) fn set(&mut self, binding: BindingId, origin: BinderOrigin) {
        if origin == BinderOrigin::Written {
            self.rarer.remove(&binding);
        } else {
            self.rarer.insert(binding, origin);
        }
    }

    pub(super) fn forget_unless(&mut self, is_kept: impl Fn(BindingId) -> bool) {
        self.rarer.retain(|binding, _| is_kept(*binding));
    }

    pub fn record_answering_macro(&mut self, function: BindingId, answering: BindingId) {
        self.answering_macros.insert(function, answering);
    }

    pub fn answering_macro(&self, function: BindingId) -> Option<BindingId> {
        self.answering_macros.get(&function).copied()
    }

    pub fn set_module_paths(&mut self, module_paths: ModulePaths) {
        self.module_paths = module_paths;
    }

    pub fn module_path(&self, module: ModuleId) -> Option<&ModulePath> {
        self.module_paths.path_of(module)
    }
}

#[cfg(test)]
mod tests {
    use super::{BinderOrigin, BindingId, BindingOrigins};

    #[test]
    fn setting_a_binding_written_again_forgets_its_rarer_origin() {
        let area = BindingId::from_index(0);
        let mut origins = BindingOrigins::default();
        origins.set(area, BinderOrigin::NamedByCompiler);
        origins.set(area, BinderOrigin::Written);
        assert_eq!(origins.of(area), BinderOrigin::Written);
        assert!(origins.rarer.is_empty());
    }
}
