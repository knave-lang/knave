use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::ownership::returned::calls::ReturnedArgument;
use crate::types::TypedLambda;

#[derive(Default)]
pub struct UnreadArguments<'p> {
    unread: Vec<Option<ReturnedArgument<'p>>>,
    slots_by_parameter: FxHashMap<BindingId, Vec<usize>>,
}

impl<'p> UnreadArguments<'p> {
    pub fn add_the_rest_of(&mut self, arguments: &[ReturnedArgument<'p>]) -> usize {
        let first_slot = self.unread.len();
        (self.unread).extend(arguments.iter().map(|argument| Some(argument.rest())));
        first_slot
    }

    pub fn let_parameters_read(
        &mut self,
        lambda: &TypedLambda,
        slots_by_parameter: Vec<Vec<usize>>,
    ) {
        for (parameter, slots) in lambda.params.iter().zip(slots_by_parameter) {
            (self.slots_by_parameter.entry(parameter.binding))
                .or_default()
                .extend(slots);
        }
    }

    pub fn take_what_followed_parameters_read(
        &mut self,
        lambda: &TypedLambda,
        followed: &FxHashSet<BindingId>,
    ) -> Vec<ReturnedArgument<'p>> {
        (lambda.params.iter())
            .map(|parameter| parameter.binding)
            .filter(|parameter| followed.contains(parameter))
            .flat_map(|parameter| self.take_what_is_read_by(parameter))
            .collect()
    }

    pub fn take_what_is_read_by(&mut self, parameter: BindingId) -> Vec<ReturnedArgument<'p>> {
        let slots = self.slots_by_parameter.remove(&parameter);
        self.take(slots.unwrap_or_default())
    }

    pub fn take(&mut self, slots: Vec<usize>) -> Vec<ReturnedArgument<'p>> {
        (slots.into_iter())
            .filter_map(|slot| self.unread[slot].take())
            .collect()
    }
}
