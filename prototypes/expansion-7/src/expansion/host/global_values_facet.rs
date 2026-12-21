use crate::expansion::Expansion;
use crate::interpret::GlobalValues;
use crate::requests::{EvaluatedGlobal, Handled};
use crate::syntax::{Diagnostic, Form};

pub struct GlobalValuesFacet<'h, 's> {
    expansion: &'h mut Expansion<'s>,
}

impl<'h, 's> GlobalValuesFacet<'h, 's> {
    pub fn new(expansion: &'h mut Expansion<'s>) -> Self {
        Self { expansion }
    }
}

impl GlobalValues for GlobalValuesFacet<'_, '_> {
    fn global_value(&mut self, name: &str) -> Result<Form, Diagnostic> {
        EvaluatedGlobal(name).handle(self.expansion)
    }
}
