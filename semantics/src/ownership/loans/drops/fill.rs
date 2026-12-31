use std::collections::BTreeSet;
use std::rc::Rc;

use super::replaced_values::ReplacedValues;
use crate::core::BindingId;
use crate::ownership::loans::destructors::ReadSlots;
use crate::ownership::loans::holdings::Holdings;
use crate::ownership::loans::loan_id::LoanId;
use crate::ownership::loans::point_id::PointId;
use crate::ownership::loans::value_regions::ValueRegions;

pub struct Fill {
    value: BindingId,
    at: PointId,
    held: Holdings,
    read: Rc<ReadSlots>,
    extent: Extent,
}

#[derive(PartialEq, Eq)]
enum Extent {
    Whole,
    Part,
}

impl Fill {
    pub fn whole(value: BindingId, at: PointId, (held, read): (Holdings, Rc<ReadSlots>)) -> Self {
        Self {
            value,
            at,
            held,
            read,
            extent: Extent::Whole,
        }
    }

    pub fn part(value: BindingId, at: PointId, held: (Holdings, Rc<ReadSlots>)) -> Self {
        Self {
            extent: Extent::Part,
            ..Self::whole(value, at, held)
        }
    }

    pub fn holding_no(self, replaced: &ReplacedValues) -> Self {
        Self {
            held: replaced.left_out_of(self.held),
            ..self
        }
    }

    pub fn value(&self) -> BindingId {
        self.value
    }

    pub fn at(&self) -> PointId {
        self.at
    }

    pub fn loans_read_by_its_drop(&self, regions: &ValueRegions) -> BTreeSet<LoanId> {
        (regions.slotted(&self.held))
            .filter(|(slot, _)| self.read.include(*slot))
            .map(|(_, loan)| loan)
            .collect()
    }

    pub fn replaces_the_value(&self) -> bool {
        self.extent == Extent::Whole
    }
}
