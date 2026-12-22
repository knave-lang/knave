use crate::types::Type;

pub(super) struct TypeParts;

impl TypeParts {
    pub(super) fn changed(ty: &Type, change: impl FnMut(&Type) -> Type) -> Type {
        let mut change = change;
        match ty {
            Type::Named(name, parts) => Type::Named(*name, parts.iter().map(change).collect()),
            Type::Ref(lifetime, inner) => Type::Ref(*lifetime, Box::new(change(inner))),
            Type::Mut(lifetime, inner) => Type::Mut(*lifetime, Box::new(change(inner))),
            _ => ty.clone(),
        }
    }

    pub(super) fn changed_beside(
        ty: &Type,
        other: &Type,
        change: fn(&Type, &Type) -> Type,
    ) -> Type {
        let other = if ty.is_reference() {
            other
        } else {
            other.referent()
        };
        if !ty.shares_head_with(other) {
            return ty.clone();
        }
        let mut others = other.parts().into_iter();
        Self::changed(ty, |part| {
            others
                .next()
                .map_or_else(|| part.clone(), |other| change(part, other))
        })
    }
}
