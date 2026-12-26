use crate::core::BinderOrigin;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SymbolRole {
    Binds,
    Reads,
    Neither,
}

impl SymbolRole {
    pub fn of_binder(origin: BinderOrigin) -> Self {
        match origin {
            BinderOrigin::Written => Self::Binds,
            BinderOrigin::Introduced | BinderOrigin::NamedByCompiler => Self::Neither,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Binds => "binds",
            Self::Reads => "reads",
            Self::Neither => "none",
        }
    }
}
