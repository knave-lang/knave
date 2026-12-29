use super::held_value::HeldValue;
use super::holdings::Holdings;
use super::loan_rules::LoanRules;
use super::passed_flows::PassedFlows;
use crate::ownership::loan_slots::SlotLinks;
use crate::types::{PassedCall, Type, TypedLambda};

pub struct LostBorrows<'c> {
    rules: &'c LoanRules<'c>,
    call: PassedCall<'c>,
    flows: Option<&'c PassedFlows<'c>>,
}

impl<'c> LostBorrows<'c> {
    pub fn new(
        rules: &'c LoanRules<'c>,
        call: PassedCall<'c>,
        flows: Option<&'c PassedFlows<'c>>,
    ) -> Self {
        Self { rules, call, flows }
    }

    pub fn held_within(lambda: &TypedLambda, enclosing: Holdings) -> Holdings {
        let anywhere = SlotLinks::everywhere();
        (lambda.params.iter())
            .map(|parameter| Holdings::from(HeldValue::of(parameter.binding)).moved(&anywhere))
            .fold(enclosing, Holdings::merged)
    }

    pub fn may_happen_beside(&self, called: &Holdings) -> bool {
        !called.is_empty() || !self.parameters_are_followed()
    }

    fn parameters_are_followed(&self) -> bool {
        self.call.callee.ty.parameters().is_some_and(|parameters| {
            (parameters.iter().enumerate()).all(|(position, parameter)| {
                self.shows_where_it_goes(position, parameter)
                    && self.shows_what_it_gives(position, parameter)
            })
        })
    }

    fn shows_where_it_goes(&self, position: usize, parameter: &Type) -> bool {
        !self.rules.borrow_holding_types().include(parameter)
            || self.is_tied(position)
            || (self.rules.ties()).leave_out(self.call.callee, position)
    }

    fn is_tied(&self, position: usize) -> bool {
        let ties = self.rules.ties();
        ties.kept_by_the_result_of(self.call.callee)
            .includes_argument(position)
            || (ties.of(self.call)).is_some_and(|ties| ties.tie_at(position).is_some())
    }

    fn shows_what_it_gives(&self, position: usize, parameter: &Type) -> bool {
        !PassedFlows::gives_a_borrow(parameter, self.rules)
            || self.flows.is_some_and(|flows| flows.show(position))
    }
}
