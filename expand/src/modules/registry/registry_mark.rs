use super::ModuleRegistry;
use crate::modules::module_status::ModuleStatus;

pub struct RegistryMark {
    statuses: Vec<ModuleStatus>,
}

impl RegistryMark {
    pub fn of(modules: &ModuleRegistry) -> Self {
        let statuses = modules.records.iter().map(|record| record.status.clone());
        Self {
            statuses: statuses.collect(),
        }
    }

    pub fn restore(self, modules: &mut ModuleRegistry) {
        let registered = self.statuses.len();
        modules.by_path.retain(|_, id| id.index() < registered);
        for (index, status) in self.statuses.into_iter().enumerate() {
            modules.records.get_mut(index).status = status;
        }
        for index in registered..modules.records.len() {
            modules.records.get_mut(index).status.undo_loading();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::RegistryMark;
    use crate::core::{ModuleId, ModulePath};
    use crate::modules::{ModuleRecord, ModuleRegistry, ModuleScopes};
    use crate::scope::{ScopeKind, Scopes};

    #[derive(Default)]
    struct UndoneFixture {
        scopes: Scopes,
        modules: ModuleRegistry,
    }

    impl UndoneFixture {
        fn load(&mut self, path: &str) -> ModuleId {
            let scopes = ModuleScopes::new(
                self.scopes.fresh(ScopeKind::Module),
                self.scopes.fresh(ScopeKind::Module),
            );
            let id = self.modules.register(ModulePath::new(path), scopes);
            self.modules.finish_loading(id);
            id
        }

        fn undo_the_load_of_shapes() -> (Self, ModuleId) {
            let mut fixture = Self::default();
            fixture.load("geometry");
            let mark = RegistryMark::of(&fixture.modules);
            let undone = fixture.load("shapes");
            mark.restore(&mut fixture.modules);
            (fixture, undone)
        }

        fn listed(&self) -> Vec<&str> {
            let records = self.modules.records().map(ModuleRecord::path);
            records.map(ModulePath::as_str).collect()
        }

        fn finds(&self, path: &str) -> bool {
            self.modules.find(&ModulePath::new(path)).is_some()
        }
    }

    #[test]
    fn an_undone_module_is_neither_found_nor_listed() {
        let (fixture, _) = UndoneFixture::undo_the_load_of_shapes();
        assert!(!fixture.finds("shapes"));
        assert_eq!(fixture.listed(), ["geometry"]);
    }

    #[test]
    fn a_module_from_before_the_mark_stays_found() {
        let (fixture, _) = UndoneFixture::undo_the_load_of_shapes();
        assert!(fixture.finds("geometry"));
    }

    #[test]
    fn a_module_loaded_again_takes_a_new_id() {
        let (mut fixture, undone) = UndoneFixture::undo_the_load_of_shapes();
        assert_ne!(fixture.load("shapes"), undone);
        assert_eq!(fixture.listed(), ["geometry", "shapes"]);
    }
}
