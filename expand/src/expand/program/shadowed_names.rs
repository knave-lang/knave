use rustc_hash::FxHashMap;

use crate::core::{BindingId, CoreModule, ExprKind, Lambda};
use crate::expand::top_level_lookup::TopLevelLookup;
use crate::modules::ModuleOrigin;

#[derive(Clone, Default)]
pub struct ShadowedNames {
    top_level_bindings: FxHashMap<BindingId, BindingId>,
}

impl ShadowedNames {
    pub(in crate::expand) fn of(modules: &[CoreModule], lookup: &TopLevelLookup<'_>) -> Self {
        let mut shadowed = Self::default();
        for module in modules.iter().filter(|module| Self::is_project(module)) {
            for lambda in Self::functions(module) {
                shadowed.record(module, lambda, lookup);
            }
        }
        shadowed
    }

    pub fn shadowed_by(&self, parameter: BindingId) -> Option<BindingId> {
        self.top_level_bindings.get(&parameter).copied()
    }

    fn is_project(module: &CoreModule) -> bool {
        ModuleOrigin::new(&module.path, module.library.as_deref()).is_project()
    }

    fn functions(module: &CoreModule) -> impl Iterator<Item = &Lambda> {
        module
            .definitions()
            .filter_map(|(_, value)| match value.kind() {
                ExprKind::Fn(lambda) => Some(lambda.as_ref()),
                _ => None,
            })
    }

    fn record(&mut self, module: &CoreModule, lambda: &Lambda, lookup: &TopLevelLookup<'_>) {
        for parameter in &lambda.params {
            if let Some(top_level) = lookup.global(module.id, lookup.name(parameter.binding)) {
                self.top_level_bindings.insert(parameter.binding, top_level);
            }
        }
    }
}
