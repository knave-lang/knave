use crate::types::{ClosureKind, Type};

pub(super) struct HeldClosureKinds<'t> {
    source: &'t Type,
}

impl<'t> HeldClosureKinds<'t> {
    pub(super) fn of(source: &'t Type) -> Self {
        Self { source }
    }

    pub(super) fn raise_in(&self, holder: &mut Type) {
        Self::raise(holder, self.source);
    }

    pub(super) fn are_callable_again(&self) -> bool {
        Self::all_are_fn(self.source)
    }

    pub(super) fn outermost(ty: &Type) -> ClosureKind {
        match ty {
            Type::Function(kind, _, _) => *kind,
            _ => ClosureKind::Fn,
        }
    }

    pub(super) fn all_fn(ty: &Type) -> Type {
        match ty {
            Type::Function(_, parameters, result) => {
                Type::Function(ClosureKind::Fn, parameters.clone(), result.clone())
            }
            Type::Named(name, parts) => {
                Type::Named(*name, parts.iter().map(Self::all_fn).collect())
            }
            Type::Ref(lifetime, inner) => Type::Ref(*lifetime, Box::new(Self::all_fn(inner))),
            Type::Mut(lifetime, inner) => Type::Mut(*lifetime, Box::new(Self::all_fn(inner))),
            _ => ty.clone(),
        }
    }

    fn raise(holder: &mut Type, source: &Type) {
        match holder {
            Type::Ref(_, inner) | Type::Mut(_, inner) => Self::raise(inner, source.referent()),
            Type::Function(kind, _, _) => {
                if let Type::Function(held, _, _) = source.referent() {
                    *kind = (*kind).max(*held);
                }
            }
            Type::Named(name, parts) => match source.referent() {
                Type::Named(source_name, source_parts) if name == source_name => {
                    for (part, source_part) in parts.iter_mut().zip(source_parts) {
                        Self::raise(part, source_part);
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }

    fn all_are_fn(ty: &Type) -> bool {
        match ty {
            Type::Function(kind, _, _) => *kind == ClosureKind::Fn,
            Type::Named(_, parts) => parts.iter().all(Self::all_are_fn),
            Type::Ref(_, inner) | Type::Mut(_, inner) => Self::all_are_fn(inner),
            _ => true,
        }
    }
}
