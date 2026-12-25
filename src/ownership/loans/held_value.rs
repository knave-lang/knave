use super::kept_captures::KeptCaptures;
use super::value_placement::ValuePlacement;
use crate::core::BindingId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HeldRole {
    Value,
    CallResult,
}

impl HeldRole {
    pub fn of(self, binding: BindingId) -> HeldValue {
        HeldValue {
            binding,
            role: self,
            placement: ValuePlacement::UNMOVED,
            kept_captures: KeptCaptures::All,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct HeldValue {
    binding: BindingId,
    role: HeldRole,
    placement: ValuePlacement,
    kept_captures: KeptCaptures,
}

impl HeldValue {
    pub fn of(binding: BindingId) -> Self {
        HeldRole::Value.of(binding)
    }

    pub fn role(&self) -> HeldRole {
        self.role
    }

    pub fn binding(&self) -> BindingId {
        self.binding
    }

    pub fn kept_captures(&self) -> KeptCaptures {
        self.kept_captures
    }

    pub fn placement(&self) -> ValuePlacement {
        self.placement
    }

    pub fn narrowed(self, kept: KeptCaptures) -> Self {
        Self {
            kept_captures: self.kept_captures.narrowed(kept),
            ..self
        }
    }

    pub fn moved_to(self, placement: ValuePlacement) -> Self {
        Self { placement, ..self }
    }
}
