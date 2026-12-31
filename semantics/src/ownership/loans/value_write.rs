use super::holdings::Holdings;
use crate::core::BindingId;
use crate::source::Span;

pub struct ValueWrite {
    pub binding: BindingId,
    pub held: Holdings,
    pub extent: WriteExtent,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WriteExtent {
    Bound,
    Replaced { target: Span },
    Part,
}

impl ValueWrite {
    pub fn bound(binding: BindingId, held: Holdings) -> Self {
        Self {
            binding,
            held,
            extent: WriteExtent::Bound,
        }
    }

    pub fn is_a_store(&self) -> bool {
        self.extent != WriteExtent::Bound
    }

    pub fn binds_no_borrow(&self) -> bool {
        !self.is_a_store() && self.held == Holdings::default()
    }

    pub fn replaced_target(&self) -> Option<Span> {
        match self.extent {
            WriteExtent::Replaced { target } => Some(target),
            WriteExtent::Bound | WriteExtent::Part => None,
        }
    }
}
