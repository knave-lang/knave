use crate::core::BindingId;
use crate::types::ty::Type;
use crate::types::typed::{TypedDefinition, TypedExprKind};
use crate::types::unborrowed::Unborrowed;

pub(super) struct SharedParameters;

impl SharedParameters {
    pub(super) fn of(reader: &TypedDefinition, copy: &TypedDefinition) -> Vec<[BindingId; 2]> {
        let (TypedExprKind::Fn(generic), TypedExprKind::Fn(known)) =
            (&reader.value.kind, &copy.value.kind)
        else {
            return Vec::new();
        };
        (generic.params.iter().zip(&known.params))
            .filter(|(owner, known)| {
                matches!(Unborrowed::of(&owner.ty), Type::Generic(_))
                    && matches!(Unborrowed::of(&known.ty), Type::Named(..))
            })
            .map(|(owner, known)| [owner.binding, known.binding])
            .collect()
    }
}
