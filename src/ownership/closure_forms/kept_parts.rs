use super::borrow_layers::BorrowLayers;
use super::passage::Passage;
use super::sought_borrow::SoughtBorrow;
use crate::types::Type;

#[derive(Clone, Copy)]
pub(super) struct KeptParts<'p> {
    layers: BorrowLayers<'p>,
}

impl<'p> KeptParts<'p> {
    pub(super) fn new(layers: BorrowLayers<'p>) -> Self {
        Self { layers }
    }

    pub(super) fn sought_in(
        &self,
        owner: &Type,
        part: &Type,
        sought: SoughtBorrow,
    ) -> SoughtBorrow {
        sought.passed_at(sought.depth(), self.passage(owner, part))
    }

    pub(super) fn passage(&self, owner: &Type, part: &Type) -> Passage {
        let owned = owner.innermost_referent();
        let keeps_every_borrow = self.keep_every_borrow(owned, part)
            || matches!(part, Type::Ref(_, lent) if self.keep_every_borrow(owned, lent));
        if keeps_every_borrow {
            Passage::Certain
        } else {
            Passage::Possible
        }
    }

    fn keep_every_borrow(&self, owned: &Type, part: &Type) -> bool {
        owned == part
            || (self.layers.only_part_with_a_borrow(owned))
                .is_some_and(|held| self.keep_every_borrow(held, part))
    }
}
