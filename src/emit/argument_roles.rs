use super::argument_role::ArgumentRole;
use super::template::Template;
use crate::types::{OwnedPlace, TypedArgument};

pub(super) struct ArgumentRoles {
    roles: Vec<ArgumentRole>,
}

impl ArgumentRoles {
    pub(super) fn of(template: &Template, arguments: &[TypedArgument]) -> Self {
        let roles = arguments
            .iter()
            .enumerate()
            .map(|(position, argument)| Self::role(template, position, argument))
            .collect();
        Self { roles }
    }

    pub(super) fn roles(&self) -> &[ArgumentRole] {
        &self.roles
    }

    pub(super) fn places(&self) -> Vec<bool> {
        self.roles
            .iter()
            .map(|role| *role == ArgumentRole::MutPlace)
            .collect()
    }

    fn role(template: &Template, position: usize, argument: &TypedArgument) -> ArgumentRole {
        if let Some(role) = template.written_role(position) {
            role
        } else if template.indexes(position) {
            ArgumentRole::IndexReceiver
        } else if Self::is_mut_place(template, position, argument) {
            ArgumentRole::MutPlace
        } else if template.borrows(position) {
            ArgumentRole::Borrowed
        } else {
            ArgumentRole::Ordinary
        }
    }

    fn is_mut_place(template: &Template, position: usize, argument: &TypedArgument) -> bool {
        template.dereferences(position) && OwnedPlace::of(argument).is_some()
    }
}
