use crate::types::{ClosureKind, Type};

pub(super) struct HeldClosureKinds<'t> {
    carried: Vec<&'t Type>,
}

impl<'t> HeldClosureKinds<'t> {
    pub(super) fn of(carried: impl Iterator<Item = &'t Type>) -> Self {
        Self {
            carried: carried.collect(),
        }
    }

    pub(super) fn raise_in(&self, holder: &mut Type) {
        let Type::Named(_, parts) = holder else {
            return;
        };
        for part in parts {
            if let Some(kind) = self.kind_of(part) {
                Self::raise(part, kind);
            }
            self.raise_in(part);
        }
    }

    fn kind_of(&self, held: &Type) -> Option<ClosureKind> {
        let Type::Function(_, held_parameters, held_result) = held else {
            return None;
        };
        (self.carried.iter())
            .filter_map(|carried| match carried {
                Type::Function(kind, parameters, result)
                    if parameters == held_parameters && result == held_result =>
                {
                    Some(*kind)
                }
                _ => None,
            })
            .max()
    }

    fn raise(held: &mut Type, carried: ClosureKind) {
        if let Type::Function(kind, _, _) = held {
            *kind = (*kind).max(carried);
        }
    }
}
