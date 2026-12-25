use super::copy_key::CopyKey;
use crate::core::BindingId;
use crate::types::ty::Type;
use crate::types::typed::{TypedDefinition, TypedExprKind};
use crate::types::unborrowed::Unborrowed;

pub(super) struct SharedParameters<'k> {
    owners: &'k [Type],
}

impl<'k> SharedParameters<'k> {
    pub(super) fn new(key: &'k CopyKey) -> Self {
        Self {
            owners: key.owners(),
        }
    }

    pub(super) fn of(
        &self,
        reader: &TypedDefinition,
        copy: &TypedDefinition,
    ) -> Vec<[BindingId; 2]> {
        let (TypedExprKind::Fn(generic), TypedExprKind::Fn(known)) =
            (&reader.value.kind, &copy.value.kind)
        else {
            return Vec::new();
        };
        (generic.params.iter().zip(&known.params))
            .filter(|(owner, known)| {
                matches!(Unborrowed::of(&owner.ty), Type::Generic(_))
                    && self.owners.contains(Unborrowed::of(&known.ty))
            })
            .map(|(owner, known)| [owner.binding, known.binding])
            .collect()
    }
}
