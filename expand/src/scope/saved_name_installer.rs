use super::{BindingTable, SavedNames};

pub struct SavedNameInstaller;

impl SavedNameInstaller {
    pub fn install(names: SavedNames, table: &mut BindingTable) {
        table.adopt_saved(names);
    }
}
