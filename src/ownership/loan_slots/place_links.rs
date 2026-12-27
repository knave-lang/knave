use super::added_reference::AddedReference;
use super::slot_links::SlotLinks;
use super::slot_move::SlotMove;
use crate::core::ReferenceKind;

#[derive(Clone)]
pub struct PlaceLinks {
    through: SlotLinks,
    stored: SlotLinks,
    borrowed_when_read: bool,
}

impl PlaceLinks {
    pub fn whole() -> Self {
        Self {
            through: SlotLinks::default(),
            stored: SlotMove::STAY.into(),
            borrowed_when_read: false,
        }
    }

    pub fn referent(self, crossed: ReferenceKind) -> Self {
        let reference = self.stored.then(&SlotMove::TOP_ONLY.into());
        Self {
            through: match crossed {
                ReferenceKind::Shared => reference,
                ReferenceKind::Mutable => self.through.merged(reference),
            },
            stored: self.stored.then(&SlotMove::TO_THE_REFERENT.into()),
            ..self
        }
    }

    pub fn part(self, links: &SlotLinks) -> Self {
        Self {
            stored: self.stored.then(links),
            borrowed_when_read: false,
            ..self
        }
    }

    pub fn part_bound_by_a_pattern(self, links: &SlotLinks) -> Self {
        let hidden_reference = self.stored.then(&SlotMove::TOP_ONLY.into());
        Self {
            through: self.through.clone().merged(hidden_reference),
            ..self.part(links)
        }
    }

    pub fn with(self, added: AddedReference) -> Self {
        match added {
            AddedReference::None => self,
            AddedReference::ToTheField => Self {
                borrowed_when_read: true,
                ..self
            },
            AddedReference::ToACopy => Self {
                stored: self.stored.then(&SlotMove::INTO_A_REFERENCE.into()),
                ..self
            },
        }
    }

    pub fn read(self) -> SlotLinks {
        self.stored
    }

    pub fn reference(self) -> SlotLinks {
        if self.borrowed_when_read {
            self.borrowed()
        } else {
            self.stored.merged(self.through)
        }
    }

    pub fn borrowed(self) -> SlotLinks {
        self.stored
            .then(&SlotMove::INTO_A_REFERENCE.into())
            .merged(self.through)
    }
}
