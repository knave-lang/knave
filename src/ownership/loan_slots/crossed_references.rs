use std::iter;

use crate::core::ReferenceKind;
use crate::types::Type;

pub struct CrossedReferences<'t> {
    ty: &'t Type,
}

impl<'t> CrossedReferences<'t> {
    pub fn of(ty: &'t Type) -> Self {
        Self { ty }
    }

    pub fn include_a_shared_one(&self) -> bool {
        self.kinds().any(|kind| kind == ReferenceKind::Shared)
    }

    pub fn kinds(&self) -> impl Iterator<Item = ReferenceKind> + use<'t> {
        iter::successors(Self::reference(self.ty), |(_, referent)| {
            Self::reference(referent)
        })
        .map(|(kind, _)| kind)
    }

    fn reference(ty: &Type) -> Option<(ReferenceKind, &Type)> {
        match ty {
            Type::Ref(_, referent) => Some((ReferenceKind::Shared, referent)),
            Type::Mut(_, referent) => Some((ReferenceKind::Mutable, referent)),
            _ => None,
        }
    }
}
