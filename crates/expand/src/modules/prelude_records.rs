use super::prelude_index::PreludeIndex;
use super::prelude_source_files::{EmbeddedRecordPositions, PreludeSourceFiles};
use super::registry::{ModuleRecord, ModuleRegistry};
use crate::core::ModuleId;
use crate::scope::{ModulePathBytes, SavedModulePaths, SavedPositions};

pub struct BuiltPreludeRecords {
    records: Vec<ModuleRecord>,
}

impl BuiltPreludeRecords {
    pub fn of(records: Vec<ModuleRecord>) -> Self {
        Self { records }
    }
}

impl serde::Serialize for BuiltPreludeRecords {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let paths = self.records.iter().map(|record| record.path().as_str());
        let sources = EmbeddedRecordPositions::of(&self.records);
        (&self.records, ModulePathBytes::of(paths), sources).serialize(serializer)
    }
}

#[derive(Default, serde::Deserialize)]
#[serde(bound(deserialize = "'de: 'static"))]
pub struct PreludeRecords {
    records: Vec<ModuleRecord>,
    paths: SavedModulePaths,
    sources: SavedPositions,
}

impl PreludeRecords {
    pub fn index(&self, first: ModuleId) -> PreludeIndex {
        PreludeIndex::new(first, self.paths)
    }

    pub fn source_files(&self) -> PreludeSourceFiles {
        PreludeSourceFiles::new(self.paths, self.sources)
    }

    #[cfg(test)]
    pub fn records(&self) -> impl Iterator<Item = &ModuleRecord> {
        self.records.iter()
    }

    pub fn install_into(self, registry: &mut ModuleRegistry) {
        registry.adopt_saved(self.records, self.paths);
    }
}
