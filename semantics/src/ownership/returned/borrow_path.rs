use crate::core::PrimitiveType;
use crate::types::{Type, TypedProgram};

#[derive(Clone, Copy)]
pub struct BorrowPath<'p> {
    program: &'p TypedProgram,
}

impl<'p> BorrowPath<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn is_the_only_one_of(&self, ty: &Type) -> bool {
        match ty {
            Type::Ref(_, referent) => self.ends_or_goes_on_in(referent),
            Type::Named(binding, arguments) => {
                !self.program.definition_holds_borrow(*binding) && self.goes_on_in_one_of(arguments)
            }
            _ => false,
        }
    }

    fn ends_or_goes_on_in(&self, referent: &Type) -> bool {
        matches!(referent, Type::Primitive(PrimitiveType::Str))
            || !self.may_hold_a_borrow(referent)
            || self.is_the_only_one_of(referent)
    }

    fn goes_on_in_one_of(&self, arguments: &[Type]) -> bool {
        let mut borrowers = (arguments.iter()).filter(|argument| self.may_hold_a_borrow(argument));
        borrowers
            .next()
            .is_some_and(|borrower| self.is_the_only_one_of(borrower))
            && borrowers.next().is_none()
    }

    pub fn may_hold_a_borrow(&self, ty: &Type) -> bool {
        self.program.type_holds_borrow(ty) || Self::is_or_stores_a_text_view(ty)
    }

    fn is_or_stores_a_text_view(ty: &Type) -> bool {
        ty.is_held_as_view() || ty.parts().into_iter().any(Self::is_or_stores_a_text_view)
    }
}
