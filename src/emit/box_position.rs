use crate::types::Type;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum GuardBox {
    Arm,
    Nested,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum BoxPosition {
    Owned,
    Shared,
    Mutable,
}

impl BoxPosition {
    pub(super) fn of(ty: &Type) -> Self {
        match ty {
            Type::Ref(_, _) => BoxPosition::Shared,
            Type::Mut(_, _) => BoxPosition::Mutable,
            _ => BoxPosition::Owned,
        }
    }

    pub(super) fn peel_expression(self, name: &str) -> String {
        match self {
            BoxPosition::Owned => format!("*{name}"),
            BoxPosition::Shared => format!("&**{name}"),
            BoxPosition::Mutable => format!("&mut **{name}"),
        }
    }

    pub(super) fn guard_expression(self, name: &str, guard_box: GuardBox) -> String {
        match guard_box {
            GuardBox::Nested => format!("&**{name}"),
            GuardBox::Arm => match self {
                BoxPosition::Owned => format!("&*{name}"),
                BoxPosition::Shared | BoxPosition::Mutable => format!("&**{name}"),
            },
        }
    }
}
