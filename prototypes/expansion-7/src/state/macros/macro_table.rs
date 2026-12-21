use std::collections::BTreeMap;

use crate::interpret::MacroCode;

#[derive(Default)]
pub struct MacroTable {
    macros: BTreeMap<String, MacroCode>,
}

impl MacroTable {
    pub fn define(&mut self, name: &str, code: MacroCode) {
        self.macros.insert(name.to_string(), code);
    }

    pub fn code(&self, name: &str) -> Option<MacroCode> {
        self.macros.get(name).cloned()
    }
}
