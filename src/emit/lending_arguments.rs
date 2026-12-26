use super::placed_arguments::PlacedArguments;
use crate::types::{OpaqueTypes, Type, TypedProgram};

pub(super) struct LendingArguments<'a> {
    program: &'a TypedProgram,
    placed: &'a PlacedArguments<'a>,
}

impl<'a> LendingArguments<'a> {
    pub(super) fn new(program: &'a TypedProgram, placed: &'a PlacedArguments<'a>) -> Self {
        Self { program, placed }
    }

    pub(super) fn need_a_match(&self, conflicting: &[usize], movable: &[usize]) -> bool {
        self.any(conflicting, |ty| self.hides_its_borrow(ty))
            || self.result_may_lend() && self.any(movable, |ty| self.may_lend(ty))
    }

    fn any(&self, positions: &[usize], holds: impl Fn(&Type) -> bool) -> bool {
        let parameters = self.placed.method().parameters().unwrap_or_default();
        (positions.iter())
            .filter(|position| self.placed.is_computed(**position))
            .any(|position| holds(&parameters[*position]))
    }

    fn result_may_lend(&self) -> bool {
        self.placed
            .method()
            .parts()
            .last()
            .is_some_and(|result| self.may_lend(result))
    }

    fn may_lend(&self, ty: &Type) -> bool {
        self.program.type_holds_borrow(ty) || self.hides_its_borrow(ty)
    }

    fn hides_its_borrow(&self, ty: &Type) -> bool {
        let rust_types = self.program.declarations.types().rust_types();
        matches!(ty, Type::Function(..)) || OpaqueTypes::new(rust_types).occur_in(ty)
    }
}
