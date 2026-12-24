use super::argument_role::ArgumentRole;
use super::template::Template;
use super::type_arguments::TypeArguments;
use crate::core::TemplatePlaceholders;
use crate::types::{OwnedPlace, TypedArgument};

pub(super) struct ArgumentRoles<'t> {
    template: &'t Template,
    types: &'t TypeArguments<'t>,
}

impl<'t> ArgumentRoles<'t> {
    pub(super) fn new(template: &'t Template, types: &'t TypeArguments<'t>) -> Self {
        Self { template, types }
    }

    pub(super) fn of(&self, arguments: &[TypedArgument]) -> Vec<ArgumentRole> {
        (arguments.iter().enumerate())
            .map(|(position, argument)| self.role(position, argument))
            .collect()
    }

    fn role(&self, position: usize, argument: &TypedArgument) -> ArgumentRole {
        if let Some(role) = self.template.written_role(position) {
            role
        } else if self.template.indexes(position) {
            ArgumentRole::IndexReceiver
        } else if self.is_mut_place(position, argument) {
            ArgumentRole::MutPlace
        } else if self.template.borrows(position)
            && !self.is_a_borrowed_reference(position, argument)
        {
            ArgumentRole::Borrowed
        } else {
            ArgumentRole::Ordinary
        }
    }

    fn is_mut_place(&self, position: usize, argument: &TypedArgument) -> bool {
        self.template.dereferences(position) && OwnedPlace::of(argument).is_some()
    }

    fn is_a_borrowed_reference(&self, position: usize, argument: &TypedArgument) -> bool {
        TemplatePlaceholders::from(self.template).borrow_again(position)
            && self.types.bind_a_reference(&argument.value.ty)
    }
}
