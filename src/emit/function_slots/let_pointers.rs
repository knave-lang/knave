use rustc_hash::FxHashMap;

use super::found_slots::FoundSlots;
use super::held_types::HeldTypes;
use super::known_parameters::KnownParameters;
use super::slot_type::SlotType;
use super::written_sites::WrittenSites;
use crate::core::BindingId;
use crate::emit::closure_hold::ClosureHold;
use crate::emit::held_closures::HeldClosures;
use crate::types::Type;

#[derive(Default)]
pub(super) struct LetPointers {
    held: FxHashMap<BindingId, HeldClosures>,
}

impl LetPointers {
    pub(super) fn of(found: &FoundSlots, sites: &WrittenSites) -> Self {
        if found.written_lets.is_empty() {
            return Self::default();
        }
        let types = KnownParameters::held_types(&found.slots, sites);
        Self {
            held: (found.written_lets.iter())
                .map(|(local, shape)| (*local, Self::pointers_of(shape, &types)))
                .collect(),
        }
    }

    pub(super) fn within(&self, local: BindingId) -> HeldClosures {
        (self.held.get(&local).cloned()).unwrap_or(HeldClosures::None)
    }

    fn pointers_of(shape: &Type, types: &HeldTypes) -> HeldClosures {
        match shape {
            Type::Var(slot) if types.get(*slot) == Some(SlotType::Pointer) => {
                HeldClosures::Closure(ClosureHold::Coercible)
            }
            Type::Named(_, parts) => HeldClosures::Parts(
                (parts.iter())
                    .map(|part| Self::pointers_of(part, types))
                    .collect(),
            ),
            Type::Ref(_, inner) | Type::Mut(_, inner) => {
                HeldClosures::Borrowed(Box::new(Self::pointers_of(inner, types)))
            }
            _ => HeldClosures::None,
        }
    }
}
