mod expansion_callbacks_facet;
mod global_values_facet;
mod group_lending;

use super::Expansion;
use crate::interpret::Host;

pub struct MacroHost<'h, 's> {
    expansion: &'h mut Expansion<'s>,
}

impl<'h, 's> MacroHost<'h, 's> {
    pub fn new(expansion: &'h mut Expansion<'s>) -> Self {
        Self { expansion }
    }
}

impl Host for MacroHost<'_, '_> {}
