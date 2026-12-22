use crate::core::BindingId;
use crate::types::ty::Type;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CopyKey {
    pub reader: BindingId,
    pub owners: Vec<Type>,
}

impl CopyKey {
    pub(super) fn declaration_order(&self) -> (BindingId, Vec<BindingId>, String) {
        let named = self.owners.iter().flat_map(Self::named).collect();
        (self.reader, named, format!("{:?}", self.owners))
    }

    fn named(owner: &Type) -> Vec<BindingId> {
        let head = match owner {
            Type::Named(binding, _) => Some(*binding),
            _ => None,
        };
        let parts = owner.parts().into_iter().flat_map(Self::named);
        head.into_iter().chain(parts).collect()
    }
}
