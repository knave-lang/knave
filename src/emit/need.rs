use crate::core::{BindingId, Literal};
use crate::types::{Type, TypedMatch, TypedPatternKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Need {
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
    ReadForPart,
    Read,
}

impl Need {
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

    pub(super) fn of_head_alone(self) -> Self {
        match self.settling {
            Settling::Named => Self::of(Settling::Linked),
            _ => Self::of(Settling::Linked).with_head(self.head),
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

    pub(super) fn beside_a_literal(self) -> Self {
        match self {
            Self::Waits(local) | Self::LiteralWaits(local) => Self::LiteralWaits(local),
            Self::Named => Self::Named,
            _ => Self::Literal,
        }
    }
}

impl Head {
    pub(super) fn of_component(self) -> Self {
        match self {
            Self::Opened | Self::Read => Self::Opened,
            Self::Part | Self::Whole | Self::ReadForPart => Self::Part,
        }
    }

    pub(super) fn read(self) -> Self {
        match self {
            Self::Part | Self::ReadForPart => Self::ReadForPart,
            Self::Whole | Self::Opened | Self::Read => Self::Read,
        }
    }

    pub(super) fn known(self) -> Self {
        match self {
            Self::Read => Self::Whole,
            Self::ReadForPart => Self::Part,
            _ => self,
        }
    }

    pub(super) fn opened(self) -> Self {
        match self {
            Self::Whole => Self::Opened,
            _ => self,
        }
    }

    pub(super) fn is_read(self) -> bool {
        matches!(self, Self::Read | Self::ReadForPart)
    }
}
