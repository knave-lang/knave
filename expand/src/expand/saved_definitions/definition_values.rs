use std::rc::Rc;

use super::{PendingDefinitions, SavedDefinitions};
use crate::core::{BindingId, CoreModule, Expr};

#[derive(Default)]
pub struct DefinitionValues {
    expanded: Vec<(BindingId, Rc<Expr>)>,
    saved: SavedDefinitions,
}

impl DefinitionValues {
    pub fn of<'m>(
        pending: &PendingDefinitions,
        modules: impl IntoIterator<Item = &'m CoreModule>,
    ) -> Self {
        let definitions = modules.into_iter().flat_map(CoreModule::definitions);
        Self {
            expanded: definitions
                .map(|(binding, value)| (binding, Rc::clone(value)))
                .collect(),
            saved: pending.saved,
        }
    }

    pub fn value_of(&self, binding: BindingId) -> Option<Rc<Expr>> {
        let mut expanded = self.expanded.iter();
        expanded
            .find(|(defined, _)| *defined == binding)
            .map(|(_, value)| Rc::clone(value))
            .or_else(|| self.saved.value_of(binding))
    }
}
