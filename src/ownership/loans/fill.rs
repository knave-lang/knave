use super::holdings::Holdings;
use super::point_id::PointId;
use crate::core::BindingId;

pub struct Fill {
    value: BindingId,
    at: PointId,
    held: Holdings,
    extent: Extent,
}

#[derive(PartialEq, Eq)]
enum Extent {
    Whole,
    Part,
}

impl Fill {
    pub fn whole(value: BindingId, at: PointId, held: Holdings) -> Self {
        Self {
            value,
            at,
            held,
            extent: Extent::Whole,
        }
    }

    pub fn part(value: BindingId, at: PointId, held: Holdings) -> Self {
        Self {
            value,
            at,
            held,
            extent: Extent::Part,
        }
    }

    pub fn value(&self) -> BindingId {
        self.value
    }

    pub fn at(&self) -> PointId {
        self.at
    }

    pub fn held(&self) -> &Holdings {
        &self.held
    }

    pub fn replaces_the_value(&self) -> bool {
        self.extent == Extent::Whole
    }
}
