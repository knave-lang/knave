use crate::core::BindingId;

pub(in crate::expand) enum Attachment {
    Named(Vec<BindingId>),
    Impl(Vec<Vec<BindingId>>),
    TypeRow(Vec<BindingId>),
    FailedCall(Vec<BindingId>),
}

impl Attachment {
    pub(super) fn subjects(&self) -> Vec<BindingId> {
        match self {
            Self::Named(names) | Self::TypeRow(names) | Self::FailedCall(names) => names.clone(),
            Self::Impl(parts) => parts.concat(),
        }
    }
}
