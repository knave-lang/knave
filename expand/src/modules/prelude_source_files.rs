use super::embedded_files::EmbeddedModules;
use super::registry::ModuleRecord;
use crate::core::ModulePath;
use crate::language::Language;
use crate::scope::{ModulePathBytes, PositionBytes, SavedModulePaths, SavedPositions};
use crate::source::EmbeddedSources;

#[derive(serde::Serialize)]
pub(super) struct EmbeddedRecordPositions {
    positions: PositionBytes,
}

impl EmbeddedRecordPositions {
    pub(super) fn of(records: &[ModuleRecord]) -> Self {
        let embedded = records
            .iter()
            .enumerate()
            .filter(|(_, record)| EmbeddedModules::contains(record.path()))
            .map(|(position, _)| position);
        Self {
            positions: PositionBytes::of(embedded),
        }
    }
}

#[derive(serde::Serialize)]
pub struct EmbeddedSourceList {
    paths: ModulePathBytes,
    positions: PositionBytes,
}

impl EmbeddedSourceList {
    pub fn of<'a>(embedded: impl ExactSizeIterator<Item = &'a str>) -> Self {
        Self {
            positions: PositionBytes::of(0..embedded.len()),
            paths: ModulePathBytes::of(embedded),
        }
    }
}

#[derive(Clone, Copy, serde::Deserialize)]
#[serde(bound(deserialize = "'de: 'static"))]
pub struct PreludeSourceFiles {
    paths: SavedModulePaths,
    positions: SavedPositions,
}

impl PreludeSourceFiles {
    const FIRST: usize = 0;

    pub(super) fn new(paths: SavedModulePaths, positions: SavedPositions) -> Self {
        Self { paths, positions }
    }

    pub fn first_name(&self) -> String {
        self.name(Self::FIRST)
    }

    fn path(&self, index: usize) -> &'static str {
        self.paths.path(self.positions.at(index))
    }
}

impl EmbeddedSources for PreludeSourceFiles {
    fn count(&self) -> usize {
        self.positions.count()
    }

    fn name(&self, index: usize) -> String {
        Language::file_name(self.path(index))
    }

    fn text(&self, index: usize) -> &'static str {
        let path = ModulePath::new(self.path(index));
        EmbeddedModules::text(&path).expect("a saved prelude source is an embedded module")
    }
}
