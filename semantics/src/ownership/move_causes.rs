use super::move_problem::MoveProblem;
use super::moving_owner_problems::MovingOwnerProblems;
use super::moving_read::MovingRead;
use super::owner_walk::MovedBindings;
use super::owning_parameter::OwningParameter;
use super::owning_parameter_problems::OwningParameterProblems;
use super::owning_parameters::OwningParameters;
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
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

    pub fn explained(&self, problem: MoveProblem, definition: &TypedDefinition) -> Diagnostic {
        let body = &definition.value;
        let taker = (problem.moved).and_then(|moved| self.owner_of_moved(body, moved));
        let labeled = taker
            .and_then(|owner| OwningParameterProblems::inferred_cause_label(&owner))
            .into_iter()
            .fold(problem.diagnostic, Diagnostic::with_label);
        let owner = (problem.used).and_then(|used| self.cause_of(used, definition));
        MovingOwnerProblems::explained(labeled, owner.as_ref())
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
