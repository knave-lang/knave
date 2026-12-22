use super::kept_captures::KeptCaptures;
use super::layer_placement::LayerPlacement;
use crate::core::BindingId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct HeldValue {
    binding: BindingId,
    placement: LayerPlacement,
    kept_captures: KeptCaptures,
}

impl HeldValue {
    pub fn of(binding: BindingId) -> Self {
        Self {
            binding,
            placement: LayerPlacement::UNMOVED,
            kept_captures: KeptCaptures::All,
        }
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
