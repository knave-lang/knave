use std::cell::OnceCell;

use rustc_hash::FxHashMap;

use crate::core::{CoreModule, ModuleId};

#[derive(Clone, Default)]
pub(super) struct LoadOrder {
    order: Vec<ModuleId>,
    ranks: OnceCell<FxHashMap<ModuleId, usize>>,
}

impl LoadOrder {
    pub(super) fn new(order: Vec<ModuleId>) -> Self {
        Self {
            order,
            ranks: OnceCell::new(),
        }
    }

    pub(super) fn join_if_absent(
        &self,
        modules: &mut Vec<CoreModule>,
        module: ModuleId,
        decode: impl FnOnce() -> CoreModule,
    ) -> usize {
        match modules.iter().position(|held| held.id == module) {
            Some(place) => place,
            None => self.join(modules, decode()),
        }
    }

    pub(super) fn rank(&self, module: ModuleId) -> Option<usize> {
        self.ranks().get(&module).copied()
    }

    fn join(&self, modules: &mut Vec<CoreModule>, joining: CoreModule) -> usize {
        let rank = self.rank(joining.id);
        let later = modules.iter().position(|held| self.rank(held.id) > rank);
        let place = later.unwrap_or(modules.len());
        modules.insert(place, joining);
        place
    }

    fn ranks(&self) -> &FxHashMap<ModuleId, usize> {
        self.ranks.get_or_init(|| {
            let ranked = self.order.iter().enumerate();
            ranked.map(|(rank, module)| (*module, rank)).collect()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::LoadOrder;
    use crate::core::{CoreModule, ModuleId, ModulePath};
    use crate::source::SourceId;

    struct LoadedModules;

    impl LoadedModules {
        const ORDER: [usize; 4] = [3, 0, 2, 1];

        fn order() -> LoadOrder {
            LoadOrder::new(Self::ORDER.map(ModuleId::new).to_vec())
        }

        fn held(ids: &[usize]) -> Vec<CoreModule> {
            ids.iter().map(|id| Self::module(*id)).collect()
        }

        fn module(id: usize) -> CoreModule {
            let path = ModulePath::new("prelude/held");
            CoreModule::embedded(ModuleId::new(id), path, SourceId::default())
        }

        fn ids(modules: &[CoreModule]) -> Vec<usize> {
            modules.iter().map(|module| module.id.index()).collect()
        }
    }

    #[test]
    fn a_joining_module_takes_its_place_in_load_order() {
        let mut modules = LoadedModules::held(&[3, 2, 1]);
        let place = LoadedModules::order()
            .join_if_absent(&mut modules, ModuleId::new(0), || LoadedModules::module(0));
        assert_eq!(place, 1);
        assert_eq!(LoadedModules::ids(&modules), LoadedModules::ORDER);
    }

    #[test]
    fn a_held_module_does_not_join_again() {
        let mut modules = LoadedModules::held(&[3, 0]);
        let place = LoadedModules::order().join_if_absent(&mut modules, ModuleId::new(0), || {
            panic!("a held module is not decoded")
        });
        assert_eq!(place, 1);
        assert_eq!(LoadedModules::ids(&modules), [3, 0]);
    }
}
