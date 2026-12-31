use crate::core::{BindingId, ModuleId};
use crate::types::PlacedCopies;

#[derive(Default)]
pub(in crate::emit) struct ModuleItems {
    modules: Vec<usize>,
    bindings: Vec<BindingId>,
}

impl ModuleItems {
    pub fn of(items: impl Iterator<Item = (BindingId, ModuleId)>, copies: &PlacedCopies) -> Self {
        let mut sorted: Vec<(usize, BindingId)> = items
            .map(|(binding, module)| (module.index(), binding))
            .collect();
        sorted.sort_unstable_by_key(|(module, binding)| {
            (*module, copies.reader_or_itself(*binding), *binding)
        });
        let (modules, bindings) = sorted.into_iter().unzip();
        Self { modules, bindings }
    }

    pub fn held(&self) -> impl Iterator<Item = (ModuleId, BindingId)> + '_ {
        (self.modules.iter())
            .zip(&self.bindings)
            .map(|(module, binding)| (ModuleId::new(*module), *binding))
    }

    pub fn modules(&self) -> impl Iterator<Item = ModuleId> + '_ {
        (self.modules.chunk_by(|left, right| left == right)).map(|items| ModuleId::new(items[0]))
    }

    pub fn in_module(&self, module: ModuleId) -> &[BindingId] {
        let start = self.modules.partition_point(|held| *held < module.index());
        let end = self.modules.partition_point(|held| *held <= module.index());
        &self.bindings[start..end]
    }
}
