use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::ownership::text::representation::Representation;
use crate::ownership::text::slot::Slot;
use crate::ownership::text::slot_owner::SlotOwner;
use crate::ownership::text::text_position::TextPositions;
use crate::ownership::text::text_types::TextTypes;
use crate::types::Type;

pub struct BorrowerFields<'p> {
    types: TextTypes<'p>,
    followed: FxHashSet<BindingId>,
    slots: Vec<Slot>,
}

impl<'p> BorrowerFields<'p> {
    pub fn of(ty: &Type, types: TextTypes<'p>) -> Vec<Slot> {
        let mut fields = Self {
            types,
            followed: FxHashSet::default(),
            slots: Vec::new(),
        };
        fields.follow(ty);
        let in_parts = (ty.parts().into_iter()).flat_map(|part| Self::of(part, types));
        fields.slots.into_iter().chain(in_parts).collect()
    }

    fn follow(&mut self, ty: &Type) {
        if let Type::Named(binding, arguments) = ty
            && self.followed.insert(*binding)
        {
            for (owner, field) in self.types.fields_of(*binding, arguments) {
                self.add_lent_text(&owner, &field);
                self.follow(&field);
                (field.parts().into_iter()).for_each(|part| self.follow(part));
            }
        }
    }

    fn add_lent_text(&mut self, owner: &SlotOwner, field: &Type) {
        let lent = (TextPositions::of(field).into_iter())
            .filter(|position| position.written == Representation::Lent)
            .map(|position| Slot::new(owner.clone(), position.path));
        self.slots.extend(lent);
    }
}
