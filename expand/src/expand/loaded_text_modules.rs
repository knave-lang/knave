use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::module_load_site::ModuleLoadSite;
use super::second_module_path::SecondModulePath;
use super::text_module_load::TextModuleLoad;
use super::text_module_record::TextModuleRecord;
use crate::core::{CoreModule, ModuleId, ModulePath, TextOrigin};
use crate::modules::{ModuleOrigin, ModuleRegistry, RealPath};
use crate::source::{SourceId, SourceMap};

#[derive(Default)]
pub(super) struct LoadedTextModules {
    owners: FxHashMap<ModulePath, Rc<str>>,
    embedded: FxHashSet<ModulePath>,
    first_loads: FxHashMap<RealPath, ModuleLoadSite>,
    loaded_paths: FxHashMap<ModulePath, ModulePath>,
}

impl LoadedTextModules {
    pub(super) fn record(&mut self, load: TextModuleLoad, sources: &SourceMap) -> TextModuleRecord {
        let first = load
            .file
            .as_ref()
            .and_then(|file| self.first_loads.get(file));
        let record = match first {
            Some(first) => SecondModulePath::new(first.clone(), load.site.clone()).record(sources),
            None => TextModuleRecord::New,
        };
        match &record {
            TextModuleRecord::BindsTo { loaded, .. } => {
                self.loaded_paths.insert(load.site.path, loaded.clone());
            }
            TextModuleRecord::New => {
                if let Some(file) = load.file {
                    self.first_loads.insert(file, load.site.clone());
                }
                self.record_module(load.site, load.origin);
            }
            TextModuleRecord::Separate => self.record_module(load.site, load.origin),
        }
        record
    }

    fn record_module(&mut self, site: ModuleLoadSite, origin: TextOrigin) {
        if origin == TextOrigin::Embedded {
            self.embedded.insert(site.path.clone());
        }
        self.record_owner(site);
    }

    fn record_owner(&mut self, site: ModuleLoadSite) {
        if let Some(owner) = site.owner {
            self.owners.insert(site.path, owner);
        }
    }

    pub(super) fn find_module(
        &self,
        modules: &ModuleRegistry,
        path: &ModulePath,
    ) -> Option<ModuleId> {
        modules
            .find(path)
            .or_else(|| modules.find(self.loaded_paths.get(path)?))
    }

    pub(super) fn empty_module(
        &self,
        id: ModuleId,
        path: &ModulePath,
        source: SourceId,
    ) -> CoreModule {
        if self.embedded.contains(path) {
            return CoreModule::embedded(id, path.clone(), source);
        }
        let mut module = CoreModule::new(id, path.clone(), source);
        module.library = self.owner_of(path);
        module
    }

    pub(super) fn is_of_the_project(&self, path: &ModulePath) -> bool {
        ModuleOrigin::new(path, self.owner_of(path).as_deref()).is_project()
    }

    pub(super) fn owner_of(&self, path: &ModulePath) -> Option<Rc<str>> {
        self.owners.get(path).cloned()
    }
}
