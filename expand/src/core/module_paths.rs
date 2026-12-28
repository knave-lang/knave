use std::rc::Rc;

use super::{ModuleId, ModulePath};

#[derive(Clone, Default)]
pub struct ModulePaths(Rc<[(ModuleId, ModulePath)]>);

impl ModulePaths {
    pub fn new<'p>(modules: impl Iterator<Item = (ModuleId, &'p ModulePath)>) -> Self {
        Self(modules.map(|(id, path)| (id, path.clone())).collect())
    }

    pub fn path_of(&self, module: ModuleId) -> Option<&ModulePath> {
        let Self(paths) = self;
        (paths.iter())
            .find(|(id, _)| *id == module)
            .map(|(_, path)| path)
    }
}
