#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind {
    Function,
    Const,
    Static,
    Struct,
    Enum,
}

impl ItemKind {
    pub fn is_type(self) -> bool {
        matches!(self, Self::Struct | Self::Enum)
    }
}
