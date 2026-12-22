use rustc_hash::FxHashMap;

use super::definition_key::DefinitionKey;
use super::project_files::ProjectFiles;
use crate::core::{BindingArena, BindingId};

pub struct TestOnlyExports<'f> {
    files: &'f ProjectFiles,
    uses: FxHashMap<DefinitionKey, ExportUse>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportUse {
    ItsModuleAndTests,
    TestsAlone,
}

impl<'f> TestOnlyExports<'f> {
    pub fn new(files: &'f ProjectFiles, uses: FxHashMap<DefinitionKey, ExportUse>) -> Self {
        Self { files, uses }
    }

    pub fn use_of(&self, binding: BindingId, bindings: &BindingArena) -> Option<ExportUse> {
        let key = DefinitionKey::of(binding, bindings, self.files)?;
        self.uses.get(&key).copied()
    }
}
