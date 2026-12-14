mod expansion_callbacks_facet;
mod global_values_facet;

use expansion_callbacks_facet::ExpansionCallbacksFacet;
use global_values_facet::GlobalValuesFacet;

use super::Expansion;
use crate::interpret::{ExpansionCallbacks, GlobalValues, Host, Warnings};
use crate::macros::WarningsFacet;

pub struct MacroHost<'h, 's> {
    expansion: &'h mut Expansion<'s>,
}

impl<'h, 's> MacroHost<'h, 's> {
    pub fn new(expansion: &'h mut Expansion<'s>) -> Self {
        Self { expansion }
    }
}

impl Host for MacroHost<'_, '_> {
    fn global_values<T>(
        &mut self,
        use_facet: impl FnOnce(&mut dyn GlobalValues) -> T,
    ) -> Option<T> {
        Some(use_facet(&mut GlobalValuesFacet::new(self.expansion)))
    }

    fn expansion_callbacks<T>(
        &mut self,
        use_facet: impl FnOnce(&mut dyn ExpansionCallbacks) -> T,
    ) -> Option<T> {
        Some(use_facet(&mut ExpansionCallbacksFacet::new(self.expansion)))
    }

    fn warnings<T>(&mut self, use_facet: impl FnOnce(&mut dyn Warnings) -> T) -> Option<T> {
        Some(use_facet(&mut WarningsFacet::new(
            &mut self.expansion.reports.problems,
        )))
    }
}
