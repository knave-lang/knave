use crate::core::{BindingId, PrimitiveType};
use crate::types::{Collection, RustTypeTable, Type};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Demand {
    pub(super) settling: Settling,
    pub(super) head: Head,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Settling {
    Settled,
    Linked,
    Waits(BindingId),
    Open,
    Read,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Head {
    Inferred,
    Coerced,
    Known,
}

impl Demand {
    pub(super) const SETTLED: Self = Self::of(Settling::Settled);
    pub(super) const OPEN: Self = Self::of(Settling::Open);
    pub(super) const READ: Self = Self::of(Settling::Read);

    pub(super) const fn of(settling: Settling) -> Self {
        Self {
            settling,
            head: Head::Inferred,
        }
    }

    pub(super) fn behind_a_borrow(self) -> Self {
        match self.head {
            Head::Known => self,
            Head::Inferred | Head::Coerced => Self {
                head: Head::Coerced,
                ..self
            },
        }
    }

    pub(super) fn with_known_head(self) -> Self {
        Self {
            head: Head::Known,
            ..self
        }
    }

    pub(super) fn reads_a_type(self) -> bool {
        self.settling == Settling::Read || self.head == Head::Known
    }

    pub(super) fn stricter(self, other: Self) -> Self {
        if other.settling.strictness() > self.settling.strictness() {
            other
        } else {
            self
        }
    }
}

impl Settling {
    fn strictness(self) -> usize {
        match self {
            Self::Settled => 0,
            Self::Linked => 1,
            Self::Waits(_) => 2,
            Self::Open => 3,
            Self::Read => 4,
        }
    }
}

impl Head {
    pub(super) fn is_read_from(self, ty: &Type, rust_types: &RustTypeTable) -> bool {
        match self {
            Self::Inferred => false,
            Self::Coerced => {
                *ty == Type::Primitive(PrimitiveType::String)
                    || Collection::of(ty, rust_types).is_some()
            }
            Self::Known => true,
        }
    }
}
