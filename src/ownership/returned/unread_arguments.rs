use rustc_hash::FxHashMap;

use super::returned_argument::ReturnedArgument;
use crate::core::BindingId;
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

    pub fn take_what_is_read_by(&mut self, parameter: BindingId) -> Vec<ReturnedArgument<'p>> {
        (self.slots_by_parameter.remove(&parameter).into_iter())
            .flatten()
            .filter_map(|slot| self.unread[slot].take())
            .collect()
    }
}
