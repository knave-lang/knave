use crate::types::{GenericId, RestoredGeneric, Scheme, Type};

pub struct DeclaredSignature<'a> {
    body: &'a Type,
    self_generic: GenericId,
}

impl<'a> DeclaredSignature<'a> {
    pub(super) fn of(trait_method: &'a Scheme) -> Option<Self> {
        Some(Self {
            body: &trait_method.body,
            self_generic: Self::self_generic_of(trait_method)?,
        })
    }

    pub fn self_generic_of(trait_method: &Scheme) -> Option<GenericId> {
        trait_method.params.first().map(|param| param.id)
    }

    pub fn self_generic(&self) -> GenericId {
        self.self_generic
    }

    pub fn naming_self(&self, implemented: &Type) -> Type {
        RestoredGeneric::new(self.self_generic).in_type(implemented, self.body)
    }
}
