use super::ty::Type;
use super::typed::TypedArgument;

pub struct NextValue<'t> {
    argument: &'t TypedArgument,
    parameter: &'t Type,
}

impl<'t> NextValue<'t> {
    pub fn new(argument: &'t TypedArgument, parameter: &'t Type) -> Self {
        Self {
            argument,
            parameter,
        }
    }

    pub fn is_written_through(&self) -> bool {
        matches!(self.parameter, Type::Mut(..)) && !self.argument.value.ty.is_reference()
    }
}
