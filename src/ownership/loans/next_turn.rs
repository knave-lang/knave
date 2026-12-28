use crate::types::{TailCalls, Type, TypedArgument, TypedDefinition, TypedLambda};

pub struct NextTurn<'w> {
    lambda: &'w TypedLambda,
    tail_calls: TailCalls<'w>,
}

impl<'w> NextTurn<'w> {
    pub fn of(definition: &TypedDefinition, lambda: &'w TypedLambda) -> Self {
        Self {
            lambda,
            tail_calls: TailCalls::of(Some(definition.binding), lambda),
        }
    }

    pub fn values_from(&self, arguments: &[TypedArgument]) -> Option<Vec<usize>> {
        self.tail_calls
            .include(arguments)
            .then(|| self.read_in_the_next_turn(arguments))
    }

    fn read_in_the_next_turn(&self, arguments: &[TypedArgument]) -> Vec<usize> {
        (self.lambda.params.iter().zip(arguments).enumerate())
            .filter(|(_, (parameter, argument))| {
                !matches!(parameter.ty, Type::Mut(..))
                    && !argument.passes_local(parameter.binding)
                    && (self.lambda.body.expressions())
                        .any(|expr| expr.mentions_local(parameter.binding))
            })
            .map(|(position, _)| position)
            .collect()
    }
}
