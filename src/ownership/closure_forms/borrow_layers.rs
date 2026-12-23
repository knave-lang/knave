use super::borrow_depth::BorrowDepth;
use crate::core::BindingId;
use crate::types::{Borrow, Type, TypedArgument, TypedProgram};

#[derive(Clone, Copy)]
pub(super) struct BorrowLayers<'p> {
    program: &'p TypedProgram,
}

impl<'p> BorrowLayers<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn hold_a_borrow(&self, ty: &Type, depth: BorrowDepth) -> bool {
        self.borrows_from(ty, depth) > 0
    }

    pub(super) fn hold_one_borrow(&self, ty: &Type, depth: BorrowDepth) -> bool {
        self.borrows_from(ty, depth) == 1
    }

    pub(super) fn only_part_with_a_borrow<'t>(&self, owner: &'t Type) -> Option<&'t Type> {
        let Type::Named(named, arguments) = owner else {
            return None;
        };
        let mut holding = (arguments.iter())
            .filter(|argument| self.hold_a_borrow(argument, BorrowDepth::OUTERMOST));
        let only = holding.next()?;
        (holding.next().is_none() && self.lifetimes_of(*named) == 0).then_some(only)
    }

    pub(super) fn hold_a_borrow_as_passed(
        &self,
        argument: &TypedArgument,
        depth: BorrowDepth,
    ) -> bool {
        match argument.borrow {
            Borrow::Shared | Borrow::Mutable if depth.is_outermost() => true,
            Borrow::Shared | Borrow::Mutable => {
                self.hold_a_borrow(&argument.value.ty, depth.inside(1))
            }
            _ => self.hold_a_borrow(&argument.value.ty, depth),
        }
    }

    fn borrows_from(&self, ty: &Type, depth: BorrowDepth) -> usize {
        match ty {
            Type::Ref(_, inner) | Type::Mut(_, inner) if depth.is_outermost() => {
                1 + self.borrows_from(inner, depth)
            }
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.borrows_from(inner, depth.inside(1)),
            Type::Named(binding, arguments) => {
                let in_arguments =
                    (arguments.iter()).map(|argument| self.borrows_from(argument, depth));
                self.lifetimes_of(*binding) + in_arguments.sum::<usize>()
            }
            Type::Function(_, _, result) => self.borrows_from(result, depth),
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

    pub(super) fn lent_by_field<'t>(
        &self,
        owner: &Type,
        field: &str,
        read: &'t Type,
    ) -> Option<&'t Type> {
        match read {
            Type::Ref(_, stored) if !self.field_keeps_type(owner, field, read) => Some(stored),
            _ => None,
        }
    }

    fn field_keeps_type(&self, owner: &Type, field: &str, read: &Type) -> bool {
        let structs = self.program.declarations.types().structs();
        match structs.behind(owner) {
            Some(found) => (found.definition)
                .instantiated_field(field, found.arguments)
                .is_some_and(|stored| stored == *read),
            None => matches!(owner.innermost_referent(), Type::Named(_, parts)
                if parts.contains(read)),
        }
    }
}
