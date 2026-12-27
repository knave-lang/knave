pub(in crate::types) enum BorrowedStruct {
    Shared(String),
    Mutable(String),
}

impl BorrowedStruct {
    pub(in crate::types) fn name(&self) -> &str {
        match self {
            Self::Shared(name) | Self::Mutable(name) => name,
        }
    }

    pub(in crate::types) fn shown(&self) -> String {
        match self {
            Self::Shared(name) => format!("(ref {name})"),
            Self::Mutable(name) => format!("(mut {name})"),
        }
    }
}
