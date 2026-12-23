use super::kept_captures::KeptCaptures;
use super::layer_placement::LayerPlacement;
use crate::core::BindingId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HeldRole {
    Value,
    Computing,
    CallResult,
}

impl HeldRole {
    pub fn of(self, binding: BindingId) -> HeldValue {
        HeldValue {
            binding,
            role: self,
            placement: LayerPlacement::UNMOVED,
            kept_captures: KeptCaptures::All,
        }
    }

    pub fn only_computing(value: HeldValue) -> HeldValue {
        match value.role {
            Self::Value => HeldValue {
                role: Self::Computing,
                ..value
            },
            Self::Computing | Self::CallResult => value,
        }
    }

    pub fn is_kept(self, kept: KeptCaptures) -> bool {
        kept != KeptCaptures::Items || self != Self::Computing
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct HeldValue {
    binding: BindingId,
    role: HeldRole,
    placement: LayerPlacement,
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

    pub fn placement(&self) -> LayerPlacement {
        self.placement
    }

    pub fn narrowed(self, kept: KeptCaptures) -> Self {
        Self {
            kept_captures: self.kept_captures.narrowed(kept),
            ..self
        }
    }

    pub fn moved_to(self, placement: LayerPlacement) -> Self {
        Self { placement, ..self }
    }
}
