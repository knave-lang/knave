use super::saved_index::{SavedRows, SavedWords};
use crate::core::{CoreModule, ModuleId};

#[derive(Clone, Copy)]
pub(super) struct EmptiedModules {
    rows: SavedRows,
    modules: &'static [u8],
}

#[derive(Clone, Copy)]
struct EmptiedRow {
    module: u32,
    start: u32,
    end: u32,
}

impl EmptiedRow {
    const WORDS: usize = 3;

    fn read(rows: &SavedRows, row: usize) -> Self {
        Self {
            module: rows.word(row, 0),
            start: rows.word(row, 1),
            end: rows.word(row, 2),
        }
    }

    fn write(self, bytes: &mut Vec<u8>) {
        SavedWords::write(&[self.module, self.start, self.end], bytes);
    }
}

impl Default for EmptiedModules {
    fn default() -> Self {
        Self::borrowing(&[], &[])
    }
}

impl EmptiedModules {
    pub(super) fn borrowing(rows: &'static [u8], modules: &'static [u8]) -> Self {
        Self {
            rows: SavedRows::new(rows, EmptiedRow::WORDS),
            modules,
        }
    }

    pub(super) fn module(&self, id: ModuleId) -> CoreModule {
        let row = self.row_of(id);
        let encoded = &self.modules[row.start as usize..row.end as usize];
        postcard::from_bytes(encoded).expect("a saved prelude module decodes")
    }

    fn row_of(&self, id: ModuleId) -> EmptiedRow {
        let module = SavedWords::index(id.index());
        let mut rows = self
            .rows
            .all_rows()
            .map(|row| EmptiedRow::read(&self.rows, row));
        let found = rows.find(|row| row.module == module);
        found.expect("a saved item names a saved module")
    }
}

#[derive(Default)]
pub(super) struct EmptiedModuleSaver {
    rows: Vec<u8>,
    modules: Vec<u8>,
}

impl EmptiedModuleSaver {
    pub(super) fn set_aside(&mut self, module: &CoreModule) {
        let start = SavedWords::index(self.modules.len());
        let encoded = postcard::to_allocvec(module).expect("every prelude module serializes");
        self.modules.extend(encoded);
        let row = EmptiedRow {
            module: SavedWords::index(module.id.index()),
            start,
            end: SavedWords::index(self.modules.len()),
        };
        row.write(&mut self.rows);
    }

    pub(super) fn finish(self) -> (Vec<u8>, Vec<u8>) {
        (self.rows, self.modules)
    }
}
