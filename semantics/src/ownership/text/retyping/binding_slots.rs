use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::ownership::text::slot_listing::SlotListing;
use crate::ownership::text::slot_owner::SlotOwner;

pub struct BindingSlots {
    owners: FxHashMap<BindingId, SlotOwner>,
}

impl BindingSlots {
    pub fn of(listing: &SlotListing) -> Self {
        let owners = (listing.sections().iter())
            .flat_map(|section| &section.slots)
            .filter_map(|listed| match listed.slot.owner() {
                owner @ (SlotOwner::Parameter(binding) | SlotOwner::Local(binding)) => {
                    Some((*binding, owner.clone()))
                }
                _ => None,
            })
            .collect();
        Self { owners }
    }

    pub fn owner(&self, binding: BindingId) -> Option<&SlotOwner> {
        self.owners.get(&binding)
    }
}
