use crate::core::BindingId;
use crate::types::{Borrow, GenericId, Type, TypedArgument, TypedProgram};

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
        self.borrows_at(ty, depth) > 0
    }

    pub(super) fn hold_a_borrow_as_passed(&self, argument: &TypedArgument, depth: usize) -> bool {
        match argument.borrow {
            Borrow::Shared | Borrow::Mutable if depth == 0 => true,
            Borrow::Shared | Borrow::Mutable => self.hold_a_borrow(&argument.value.ty, depth - 1),
            _ => self.hold_a_borrow(&argument.value.ty, depth),
        }
    }

    pub(super) fn borrows_at(&self, ty: &Type, depth: usize) -> usize {
        match ty {
            Type::Ref(..) | Type::Mut(..) if depth == 0 => 1,
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.borrows_at(inner, depth - 1),
            Type::Named(binding, arguments) => {
                let in_arguments =
                    (arguments.iter()).map(|argument| self.borrows_at(argument, depth));
                self.lifetimes_of(*binding) + in_arguments.sum::<usize>()
            }
            Type::Function(_, _, result) => self.borrows_at(result, depth),
            _ => 0,
        }
    }

    fn lifetimes_of(&self, named: BindingId) -> usize {
        let types = self.program.declarations.types();
        let written = (types
            .structs()
            .get(named)
            .map(|found| found.lifetimes.len()))
        .or_else(|| types.enums().get(named).map(|found| found.lifetimes.len()));
        let elided = usize::from(self.program.has_lifetime_parameter(named));
        written.map_or(0, |written| written.max(elided))
    }

    pub(super) fn field_keeps_type(&self, owner: &Type, field: &str, read: &Type) -> bool {
        let structs = self.program.declarations.types().structs();
        match structs.behind(owner) {
            Some(found) => (found.definition)
                .instantiated_field(field, found.arguments)
                .is_some_and(|stored| stored == *read),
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
