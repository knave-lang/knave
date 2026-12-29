use crate::core::ArgumentUses;
use crate::types::{ClosureKind, PassedCall, TemplateBorrows, Type, TypedProgram};

pub struct ArgumentRuns<'p> {
    templates: &'p TemplateBorrows,
}

impl<'p> ArgumentRuns<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            templates: &program.templates.borrows,
        }
    }

    pub fn may_evaluate_again(&self, call: &PassedCall<'_>, position: usize) -> bool {
        (self.templates).read_template(call.callee, false, |parsed, _| {
            ArgumentUses::of(parsed, position).may_evaluate_again()
        })
    }

    pub fn run_a_closure_once(&self, call: &PassedCall<'_>, position: usize) -> bool {
        let takes_a_closure_to_run_once = matches!(
            call.parameter(position),
            Some(Type::Function(ClosureKind::FnOnce, _, _))
        );
        takes_a_closure_to_run_once && !self.are_of_a_template(call)
    }

    fn are_of_a_template(&self, call: &PassedCall<'_>) -> bool {
        self.templates
            .read_template(call.callee, false, |_, _| true)
    }
}
