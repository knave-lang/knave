use crate::core::{BindingId, PrimitiveType};
use crate::types::{Collection, RustTypeTable, Type};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Demand {
    settling: Settling,
    head: Head,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Settling {
    Settled,
    Linked,
    Waits(BindingId),
    Open,
    Read,
    Matched,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Head {
    Part,
    Whole,
    Opened,
    Read,
}

impl Demand {
    pub(super) const SETTLED: Self = Self::of(Settling::Settled);
    pub(super) const OPEN: Self = Self::of(Settling::Open);
    pub(super) const READ: Self = Self::of(Settling::Read);
    pub(super) const MATCHED: Self = Self::of(Settling::Matched);

    pub(super) const fn of(settling: Settling) -> Self {
        Self {
            settling,
            head: Head::Whole,
        }
    }

    pub(super) fn settling(self) -> Settling {
        self.settling
    }

    pub(super) fn head(self) -> Head {
        self.head
    }

    pub(super) fn with_head(self, head: Head) -> Self {
        Self { head, ..self }
    }

    pub(super) fn behind_a_borrow(self, borrowed: &Type, rust_types: &RustTypeTable) -> Self {
        let can_be_coerced = *borrowed == Type::Primitive(PrimitiveType::String)
            || Collection::of(borrowed, rust_types).is_some();
        if can_be_coerced {
            self.with_head(Head::Read)
        } else {
            self
        }
    }

    pub(super) fn of_opened(self) -> Self {
        match self.head {
            Head::Read => Self::READ,
            Head::Whole => self.with_head(Head::Opened),
            Head::Part | Head::Opened => self,
        }
    }

    pub(super) fn combined(self, other: Self) -> Self {
        Self {
            settling: self.settling.max(other.settling),
            head: self.head.max(other.head),
        }
    }
}

impl Head {
    pub(super) fn of_component(self) -> Self {
        match self {
            Self::Opened => Self::Opened,
            Self::Part | Self::Whole | Self::Read => Self::Part,
        }
    }
}
