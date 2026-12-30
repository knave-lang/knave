pub mod slot_depth;

use super::slot_owner::SlotOwner;
use super::text_names::TextNames;
use super::type_path::TypePath;
use crate::core::BindingId;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Slot {
    owner: SlotOwner,
    path: TypePath,
}

impl From<SlotOwner> for Slot {
    fn from(owner: SlotOwner) -> Self {
        Self::new(owner, TypePath::default())
    }
}

impl Slot {
    pub fn new(owner: SlotOwner, path: TypePath) -> Self {
        Self { owner, path }
    }

    pub fn nested(&self, path: &TypePath) -> Self {
        Self::new(self.owner.clone(), self.path.joined(path))
    }

    pub fn label(&self, names: TextNames<'_>) -> String {
        format!("{}{}", self.owner_label(names), self.path)
    }

    pub fn is_stored_place(&self) -> bool {
        match self.owner {
            SlotOwner::Field(..) | SlotOwner::Global(_) => true,
            SlotOwner::Written(_) => self.is_whole(),
            _ => false,
        }
    }

    pub fn is_whole(&self) -> bool {
        self.path.is_top()
    }

    pub fn owner(&self) -> &SlotOwner {
        &self.owner
    }

    pub fn parameter(&self) -> Option<BindingId> {
        match self.owner {
            SlotOwner::Parameter(binding) if self.path.is_top() => Some(binding),
            _ => None,
        }
    }

    fn owner_label(&self, names: TextNames<'_>) -> String {
        match &self.owner {
            SlotOwner::Parameter(binding) | SlotOwner::Global(binding) => {
                names.name(*binding).to_string()
            }
            SlotOwner::Result(_) => "result".to_string(),
            SlotOwner::ClosureResult(_) => "closure result".to_string(),
            SlotOwner::Local(binding) => format!("local {}", names.name(*binding)),
            SlotOwner::Field(_, name) => name.to_string(),
            SlotOwner::Variable(..)
            | SlotOwner::TraitMethod(_)
            | SlotOwner::Value(_)
            | SlotOwner::Argument(_)
            | SlotOwner::Query(_)
            | SlotOwner::CallResult(_)
            | SlotOwner::Written(_)
            | SlotOwner::Branches(_) => String::new(),
        }
    }
}
