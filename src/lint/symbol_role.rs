#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SymbolRole {
    Binds,
    Reads,
    Neither,
}

impl SymbolRole {
    pub fn name(self) -> &'static str {
        match self {
            Self::Binds => "binds",
            Self::Reads => "reads",
            Self::Neither => "none",
        }
    }
}
