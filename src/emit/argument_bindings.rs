use super::bound_argument::BoundArgument;
use super::call_arguments::CallArguments;
use super::early_arguments::EarlyArguments;
use super::early_step::EarlyStep;
use super::fragment::Code;
use crate::types::PassedCall;

#[derive(Default)]
pub(super) struct ArgumentBindings {
    steps: Vec<EarlyStep>,
    passed: Vec<Code>,
}

impl ArgumentBindings {
    pub(super) fn of(
        early: &EarlyArguments,
        call: PassedCall,
        written: &mut dyn CallArguments,
    ) -> Self {
        let mut bindings = Self::default();
        for (position, argument) in call.arguments.iter().enumerate() {
            if !early.include(position) {
                (bindings.passed).push(written.in_the_call(position, argument));
            } else if let Some((statements, function)) =
                written.writer().function_after_statements(argument)
            {
                bindings.run(EarlyStep::in_its_own_block(statements));
                (bindings.passed).push(written.in_the_call(position, &function));
            } else {
                let bound = BoundArgument::at(position, call, written);
                bindings.run(bound.step(early.scope(), written));
                bindings.passed.push(bound.name());
            }
        }
        bindings
    }

    fn run(&mut self, step: EarlyStep) {
        let Some(last) = self.steps.pop() else {
            return self.steps.push(step);
        };
        match last.joined(step) {
            Ok(joined) => self.steps.push(joined),
            Err((last, step)) => self.steps.extend([last, step]),
        }
    }

    pub(super) fn around(self, call: impl FnOnce(Vec<Code>) -> Code) -> Code {
        (self.steps.into_iter()).rfold(call(self.passed), |call, step| step.before(call))
    }
}
