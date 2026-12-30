use super::argument_parts::ArgumentParts;
use super::returned_argument::ReturnedArgument;
use super::returned_arguments::ReturnedArguments;
use super::returned_callback::ReturnedCallback;
use crate::ownership::returned::flows::GenericFlow;
use crate::types::{PositionTie, TemplateTies, Type, TypedArgument, TypedExpr};

pub struct CallFlow<'p> {
    callee: &'p TypedExpr,
    ties: Option<TemplateTies>,
    generic: Option<GenericFlow<'p>>,
}

impl<'p> CallFlow<'p> {
    pub fn new(
        callee: &'p TypedExpr,
        ties: Option<TemplateTies>,
        generic: Option<GenericFlow<'p>>,
    ) -> Self {
        Self {
            callee,
            ties,
            generic,
        }
    }

    pub fn returned_from(&self, arguments: &'p [TypedArgument]) -> ReturnedArguments<'p> {
        ReturnedArguments {
            arguments: (arguments.iter().enumerate())
                .map(|(position, argument)| {
                    ReturnedArgument::new(argument, self.parts_at(position))
                })
                .collect(),
            callbacks: (arguments.iter().enumerate())
                .filter_map(|(position, argument)| self.callback_at(position, &argument.value))
                .collect(),
        }
    }

    pub fn parts_at(&self, position: usize) -> ArgumentParts {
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

    fn callback_at(&self, position: usize, closure: &'p TypedExpr) -> Option<ReturnedCallback<'p>> {
        let generic = self.generic.as_ref()?;
        let positions_by_parameter =
            if generic.gives_back_what_is_returned_by(position, self.callee_type()) {
                generic.positions_read_by(position, self.callee_type())
            } else if self.is_lent_at(position) && generic.returns_a_known_type_from(position) {
                Vec::new()
            } else {
                return None;
            };
        Some(ReturnedCallback::new(closure, positions_by_parameter))
    }

    fn is_lent_at(&self, position: usize) -> bool {
        (self.ties.as_ref()).is_some_and(|ties| ties.tie_at(position) == Some(PositionTie::Lent))
    }

    fn callee_type(&self) -> &'p Type {
        &self.callee.ty
    }
}
