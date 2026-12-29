use crate::types::unifier::LiteralKind;

#[derive(Clone, Copy)]
pub enum LiteralOrigin {
    Open(LiteralKind),
    Disputed(LiteralKind),
}

impl LiteralOrigin {
    pub(super) fn kind(self) -> LiteralKind {
        match self {
            Self::Open(kind) | Self::Disputed(kind) => kind,
        }
    }

    pub(super) fn is_open(self) -> bool {
        matches!(self, Self::Open(_))
    }
}
