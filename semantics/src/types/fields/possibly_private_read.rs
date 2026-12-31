use super::read_in_member::ReadInMember;
use crate::core::{BindingId, FieldLabel};
use crate::types::ty::Type;
use crate::types::unborrowed::Unborrowed;
use crate::types::unifier::Unifier;

pub struct PossiblyPrivateRead {
    owner: Type,
    label: FieldLabel,
    member: Option<BindingId>,
}

impl PossiblyPrivateRead {
    pub(in crate::types) fn new(owner: Type, label: FieldLabel) -> Self {
        Self {
            owner,
            label,
            member: None,
        }
    }

    pub(in crate::types) fn written_in(self, member: Option<BindingId>) -> Self {
        Self { member, ..self }
    }

    pub(in crate::types) fn by_name_in_member(&self) -> Option<ReadInMember> {
        let is_by_name = matches!(self.owner, Type::Generic(_));
        is_by_name.then_some((self.member, self.label.span))
    }

    pub(in crate::types) fn resolved(self, unifier: &Unifier) -> Self {
        let owner = Unborrowed::of(&unifier.substitution().resolve(&self.owner)).clone();
        Self { owner, ..self }
    }

    pub(in crate::types) fn owner(&self) -> &Type {
        &self.owner
    }

    pub(in crate::types) fn member(&self) -> Option<BindingId> {
        self.member
    }

    pub(in crate::types) fn label(&self) -> &FieldLabel {
        &self.label
    }
}
