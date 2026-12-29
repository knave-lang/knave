use super::found_move::{FoundMove, MovedParameter};
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::ownership::move_problem::MoveProblem;
use crate::ownership::moving_owner_problems::MovingOwnerProblems;
use crate::ownership::moving_read::MovingRead;
use crate::ownership::owner_walk::MovedBindings;
use crate::ownership::owning_parameter::OwningParameter;
use crate::ownership::owning_parameter_problems::OwningParameterProblems;
use crate::ownership::owning_parameters::OwningParameters;
use crate::types::owners::{MovingOwner, MovingOwners};
use crate::types::{
    PassedCall, ReturnedValues, TypedArgument, TypedDefinition, TypedExpr, TypedProgram,
};

pub struct MoveCauses<'p> {
    program: &'p TypedProgram,
    values: ReturnedValues<'p>,
    parameters: &'p OwningParameters<'p>,
    owners: &'p MovingOwners<'p>,
}

impl<'p> MoveCauses<'p> {
    pub fn new(
        program: &'p TypedProgram,
        parameters: &'p OwningParameters<'p>,
        owners: &'p MovingOwners<'p>,
    ) -> Self {
        Self {
            program,
            values: ReturnedValues::new(program),
            parameters,
            owners,
        }
    }

    pub fn explained(&self, problem: MoveProblem, definition: &TypedDefinition) -> FoundMove {
        let body = &definition.value;
        let taker = (problem.moved).and_then(|moved| self.owner_of_moved(body, moved));
        let moved_parameter = (taker.as_ref())
            .map(|owner| MovedParameter::TakenBy(owner.binding))
            .or(problem.used.map(MovedParameter::Used));
        let labeled = taker
            .and_then(|owner| OwningParameterProblems::inferred_cause_label(&owner))
            .into_iter()
            .fold(problem.diagnostic, Diagnostic::with_label);
        let owner = (problem.used).and_then(|used| self.cause_of(used, definition));
        FoundMove {
            diagnostic: MovingOwnerProblems::explained(labeled, owner.as_ref()),
            is_decided: problem.is_decided,
            moved_parameter,
        }
    }

    fn cause_of(&self, used: BindingId, definition: &TypedDefinition) -> Option<MovingOwner> {
        let moved = MovedBindings::in_function(self.program, definition).behind_binding(used);
        self.owners.cause(definition, moved)
    }

    fn owner_of_moved(&self, expr: &TypedExpr, moved: MovingRead) -> Option<OwningParameter<'p>> {
        self.owner_in_call(expr, moved).or_else(|| {
            (expr.children().into_iter()).find_map(|child| self.owner_of_moved(child, moved))
        })
    }

    fn owner_in_call(&self, expr: &TypedExpr, moved: MovingRead) -> Option<OwningParameter<'p>> {
        let PassedCall { callee, arguments } = PassedCall::of(expr)?;
        let position = (arguments.iter()).position(|argument| self.passes(argument, moved))?;
        self.parameters.of_callee(callee, position)
    }

    fn passes(&self, argument: &TypedArgument, moved: MovingRead) -> bool {
        (self.values.of_value(&argument.value).iter()).any(|value| moved.is(value))
    }
}
