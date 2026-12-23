use super::double_borrows::DoubleBorrows;
use super::held_lends::HeldLends;
use super::kept_functions::KeptFunctions;
use super::lend_flows::LendFlows;
use super::settled_types::SettledTypes;
use crate::ownership::signatures::SharedLifetimes;
use crate::types::{ParameterRole, Type, TypedDefinition, TypedLambda, TypedProgram};

pub(super) struct StrandedResult<'c, 'p> {
    pub(super) program: &'p TypedProgram,
    pub(super) settled: &'c SettledTypes<'p>,
}

impl<'p> StrandedResult<'_, 'p> {
    pub(super) fn of(
        &self,
        definition: &'p TypedDefinition,
        lambda: &'p TypedLambda,
        flows: &LendFlows<'_, 'p>,
    ) -> HeldLends<'p> {
        let (Some(tail), Type::Function(_, _, result)) = (lambda.body.tail(), &definition.value.ty)
        else {
            return HeldLends::default();
        };
        let held = flows.held_by(tail);
        let names_a_lifetime = SharedLifetimes::new(self.program)
            .is_named_by_function(&self.settled.definition(definition), lambda);
        let has_no_signature = if names_a_lifetime {
            self.hides_a_borrow_from_the_named_lifetime(&held, lambda)
        } else {
            self.program.is_function_returning_borrow(result)
        };
        if has_no_signature || self.has_no_value(&held, result) {
            held
        } else {
            HeldLends::default()
        }
    }

    fn has_no_value(&self, held: &HeldLends<'p>, result: &Type) -> bool {
        !held.hidden_owners().is_empty()
            || DoubleBorrows::are_in(result)
            || (held.reach_a_closure() && KeptFunctions::are_in_data(result))
    }

    fn hides_a_borrow_from_the_named_lifetime(
        &self,
        held: &HeldLends<'p>,
        lambda: &TypedLambda,
    ) -> bool {
        let regions = &self.program.ownership.regions;
        let named = regions.of(ParameterRole::FlowsToResult, lambda);
        held.hides_its_borrow
            && (held.arguments.iter())
                .filter_map(|argument| argument.field_place())
                .any(|place| !named.contains(&place.root))
    }
}
