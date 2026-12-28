use crate::core::FieldLabel;
use crate::source::Span;
use crate::types::ty::{GenericId, Type};
use crate::types::unborrowed::Unborrowed;
use crate::types::unifier::Unifier;

pub struct PossiblyPrivateRead {
    owner: Type,
    label: FieldLabel,
}

#[derive(PartialEq, Eq, Hash)]
pub(in crate::types) enum ReadSource<'r> {
    Parameter(GenericId, &'r str),
    Label(Span),
}

impl PossiblyPrivateRead {
    pub(in crate::types) fn new(owner: Type, label: FieldLabel) -> Self {
        Self { owner, label }
    }

    pub(in crate::types) fn resolved(self, unifier: &Unifier) -> Self {
        let owner = Unborrowed::of(&unifier.resolve(&self.owner)).clone();
        Self { owner, ..self }
    }

    pub(in crate::types) fn owner(&self) -> &Type {
        &self.owner
    }

    pub(in crate::types) fn source(&self) -> ReadSource<'_> {
        match &self.owner {
            Type::Generic(generic) => ReadSource::Parameter(*generic, &self.label.name),
            _ => ReadSource::Label(self.label.span),
        }
    }

    pub(in crate::types) fn label(&self) -> &FieldLabel {
        &self.label
    }
}
