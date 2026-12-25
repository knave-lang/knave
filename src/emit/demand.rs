use crate::core::{BindingId, Literal, PrimitiveType};
use crate::types::{Collection, RustTypeTable, Type, TypedMatch, TypedPatternKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Demand {
    settling: Settling,
    head: Head,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Settling {
    Settled,
    Literal,
    LiteralWaits(BindingId),
    Linked,
    Waits(BindingId),
    Open,
    Read,
    Named,
    MatchedByLiteral,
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

impl Settling {
    pub(super) fn of_receiver(receiver: &Type) -> Self {
        match receiver {
            Type::Ref(_, held) | Type::Mut(_, held) => Self::of_receiver(held),
            Type::Primitive(_) => Self::Named,
            _ => Self::Read,
        }
    }

    pub(super) fn of_scrutinee(matched: &TypedMatch) -> Self {
        let has_number_pattern = (matched.arms.iter()).any(|arm| {
            matches!(
                arm.pattern.kind,
                TypedPatternKind::Literal(Literal::Number(_), _)
            )
        });
        if has_number_pattern {
            Self::MatchedByLiteral
        } else {
            Self::Matched
        }
    }

    pub(super) fn of_collection(self) -> Self {
        match self {
            Self::Named => Self::Named,
            _ => Self::Read,
        }
    }

    pub(super) fn beside_a_literal(self) -> Self {
        match self {
            Self::Waits(local) | Self::LiteralWaits(local) => Self::LiteralWaits(local),
            Self::Named => Self::Named,
            _ => Self::Literal,
        }
    }

    pub(super) fn at_head(self, head: Head) -> Self {
        match head {
            Head::Read => self.max(Self::Read),
            Head::Part | Head::Whole | Head::Opened => self,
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
