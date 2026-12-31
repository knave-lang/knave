use crate::core::BindingId;

pub(in crate::expand) enum Attachment {
    Named(Vec<BindingId>),
    Impl(Vec<Vec<BindingId>>),
    ImplOfNoKnownTrait(Vec<Vec<BindingId>>),
    TypeRow(Vec<BindingId>),
}

impl Attachment {
    pub(super) fn subjects(&self) -> Vec<BindingId> {
        match self {
            Self::Named(names) | Self::TypeRow(names) => names.clone(),
            Self::Impl(parts) | Self::ImplOfNoKnownTrait(parts) => parts.concat(),
        }
    }
}
