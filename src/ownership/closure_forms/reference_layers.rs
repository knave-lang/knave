use crate::types::{GenericId, Type, TypedProgram};

#[derive(Clone, Copy)]
pub(super) struct ReferenceLayers<'p> {
    program: &'p TypedProgram,
}

impl<'p> ReferenceLayers<'p> {
    const DEEPEST: usize = 15;

    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn beneath(depth: usize, layers: usize) -> usize {
        (depth + layers).min(Self::DEEPEST)
    }

    pub(super) fn hold_a_borrow(&self, ty: &Type, depth: usize) -> bool {
        match ty {
            Type::Ref(_, inner) | Type::Mut(_, inner) => {
                depth == 0 || self.hold_a_borrow(inner, depth - 1)
            }
            Type::Named(binding, arguments) => {
                self.program.has_lifetime_parameter(*binding)
                    || (arguments.iter()).any(|argument| self.hold_a_borrow(argument, depth))
            }
            Type::Function(_, _, result) => self.hold_a_borrow(result, depth),
            _ => depth == 0 && ty.is_held_as_view(),
        }
    }

    pub(super) fn field_keeps_type(&self, owner: &Type, field: &str, read: &Type) -> bool {
        let structs = self.program.declarations.types().structs();
        match structs.behind(owner) {
            Some(found) => {
                (found.definition).holds_reference_in(field, found.arguments)
                    || (found.definition)
                        .instantiated_field(field, found.arguments)
                        .as_ref()
                        == Some(read)
            }
            None => matches!(owner.innermost_referent(), Type::Named(_, parts)
                if parts.contains(read)),
        }
    }

    pub(super) fn above(ty: &Type, generic: GenericId) -> Option<usize> {
        match ty {
            Type::Generic(found) => (*found == generic).then_some(0),
            Type::Ref(_, inner) | Type::Mut(_, inner) => {
                Self::above(inner, generic).map(|layers| layers + 1)
            }
            Type::Named(_, arguments) => (arguments.iter())
                .filter_map(|argument| Self::above(argument, generic))
                .min(),
            Type::Function(_, _, result) => Self::above(result, generic),
            _ => None,
        }
    }
}
