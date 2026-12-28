mod bound_argument;
mod early_step;

use bound_argument::BoundArgument;
use early_step::EarlyStep;

use super::argument_scope::ArgumentScope;
use super::argument_writer::ArgumentWriter;
use super::call_arguments::CallArguments;
use super::early_arguments::EarlyArguments;
use super::emitted_value::EmittedValue;
use super::fragment::Code;
use super::preceded_function::PrecededFunction;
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
        let mut bindings = Self::started_for(early);
        for (position, argument) in call.arguments.iter().enumerate() {
            let Some(scope) = early.scope_of(position) else {
                (bindings.passed).push(written.in_the_call(position, argument));
                continue;
            };
            if let Some(preceded) = written.function_after_statements(&argument.value) {
                bindings.run(Self::step_before(&preceded, scope, written.writer()));
                let function = argument.with_expression(preceded.function().clone());
                (bindings.passed).push(written.in_the_call(position, &function));
            } else {
                let bound = BoundArgument::at(position, call, written);
                bindings.run(bound.step(scope, written));
                bindings.passed.push(bound.name());
            }
        }
        bindings
    }

    fn started_for(early: &EarlyArguments) -> Self {
        let mut bindings = Self::default();
        if early.need_a_block() {
            bindings.run(EarlyStep::Block(Vec::new()));
        }
        bindings
    }

    fn step_before(
        function: &PrecededFunction,
        scope: ArgumentScope,
        writer: &mut dyn ArgumentWriter,
    ) -> EarlyStep {
        match scope {
            ArgumentScope::Match if writer.can_give_locals_to(function) => {
                let statements = writer.statements_before(function);
                EarlyStep::giving(statements, writer.locals_given_to(function))
            }
            _ if function.uses_a_local_of_its_statements() => {
                EarlyStep::Block(writer.statements_before(function))
            }
            _ => EarlyStep::in_its_own_block(writer.scoped_statements_before(function)),
        }
    }

    fn run(&mut self, step: EarlyStep) {
        if step.binds_nothing() {
            return;
        }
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

#[cfg(test)]
mod tests {
    use super::{ArgumentBindings, Code, EarlyStep};
    use crate::emit::fragment::Fragment;

    #[test]
    fn a_function_without_statements_adds_no_match_around_a_later_block() {
        let mut bindings = ArgumentBindings::default();
        bindings.run(EarlyStep::giving(Vec::new(), Vec::new()));
        bindings.run(EarlyStep::Block(vec![Fragment::Text("open();".into())]));
        let code = bindings.around(|_| Code::atom("call()")).text();
        assert!(code.contains("open();"), "{code}");
        assert!(!code.contains("match"), "{code}");
    }
}
