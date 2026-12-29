use super::argument_parts::ArgumentParts;
use super::generic_flow::GenericFlow;
use super::returned_argument::ReturnedArgument;
use super::returned_arguments::ReturnedArguments;
use super::returned_callback::ReturnedCallback;
use crate::types::{PassedCall, PositionTie, TemplateTies, Type};

pub struct CallFlow<'p> {
    call: PassedCall<'p>,
    ties: Option<TemplateTies>,
    generic: Option<GenericFlow<'p>>,
}

impl<'p> CallFlow<'p> {
    pub fn new(
        call: PassedCall<'p>,
        ties: Option<TemplateTies>,
        generic: Option<GenericFlow<'p>>,
    ) -> Self {
        Self {
            call,
            ties,
            generic,
        }
    }

    pub fn returned(&self) -> ReturnedArguments<'p> {
        ReturnedArguments {
            arguments: self.arguments(),
            callbacks: (0..self.call.arguments.len())
                .filter_map(|position| self.callback_at(position))
                .collect(),
        }
    }

    fn arguments(&self) -> Vec<ReturnedArgument<'p>> {
        (self.call.arguments.iter().enumerate())
            .map(|(position, argument)| ReturnedArgument::new(argument, self.parts_at(position)))
            .collect()
    }

    fn parts_at(&self, position: usize) -> ArgumentParts {
        if self.ties_the_contents_at(position) {
            ArgumentParts::WHOLE
        } else if self.gives_back_a_borrow_at(position) {
            ArgumentParts::CONTENTS
        } else {
            ArgumentParts::NOTHING
        }
    }

    fn ties_the_contents_at(&self, position: usize) -> bool {
        (self.ties.as_ref()).is_some_and(|ties| {
            ties.tie_at(position).is_some()
                && (!ties.may_tie_only_part_of(position) || self.shares_a_borrower_at(position))
        })
    }

    fn shares_a_borrower_at(&self, position: usize) -> bool {
        (self.generic.as_ref())
            .is_some_and(|generic| generic.shares_a_borrower_at(position, self.callee_type()))
    }

    fn gives_back_a_borrow_at(&self, position: usize) -> bool {
        (self.generic.as_ref())
            .is_some_and(|generic| generic.gives_back_a_borrow_at(position, self.callee_type()))
    }

    fn callback_at(&self, position: usize) -> Option<ReturnedCallback<'p>> {
        let generic = self.generic.as_ref()?;
        let positions_by_parameter =
            if generic.gives_back_what_is_returned_by(position, self.callee_type()) {
                generic.positions_read_by(position, self.callee_type())
            } else if self.is_lent_at(position) && generic.returns_a_known_type_from(position) {
                Vec::new()
            } else {
                return None;
            };
        let closure = &self.call.arguments[position].value;
        Some(ReturnedCallback::new(closure, positions_by_parameter))
    }

    fn is_lent_at(&self, position: usize) -> bool {
        (self.ties.as_ref()).is_some_and(|ties| ties.tie_at(position) == Some(PositionTie::Lent))
    }

    fn callee_type(&self) -> &'p Type {
        &self.call.callee.ty
    }
}
