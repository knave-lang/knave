use std::cell::OnceCell;

use rustc_hash::FxHashSet;

use super::call_form::CallForm;
use super::conflicting_arguments::ConflictingArguments;
use super::definition_locals::DefinitionLocals;
use crate::core::BindingId;
use crate::types::{PassedCall, ProgramDefinitions, TypedProgram};

pub struct EmittedOrder<'p> {
    program: &'p TypedProgram,
    mutable_locals: OnceCell<FxHashSet<BindingId>>,
}

impl<'p> EmittedOrder<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            mutable_locals: OnceCell::new(),
        }
    }

    pub fn positions(&self, call: PassedCall<'_>) -> Vec<usize> {
        let written = 0..call.arguments.len();
        let Some(last) = self.last_bound_first(call) else {
            return written.collect();
        };
        let conflicts = ConflictingArguments::of(call);
        let (bound, passed): (Vec<usize>, Vec<usize>) =
            written.partition(|position| conflicts.binds_first(*position, last));
        [bound, passed].concat()
    }

    fn last_bound_first(&self, call: PassedCall<'_>) -> Option<usize> {
        let templates = &self.program.templates.borrows;
        let form = CallForm::of(
            (self.program, call),
            |callee| templates.is_template(callee).then_some(()),
            |local| self.mutable_locals().contains(&local),
        );
        match form {
            CallForm::BlockOfArguments { last } => Some(last),
            _ => None,
        }
    }

    fn mutable_locals(&self) -> &FxHashSet<BindingId> {
        self.mutable_locals.get_or_init(|| {
            (ProgramDefinitions::new(self.program).iter())
                .map(|definition| DefinitionLocals::of(self.program, &definition.value))
                .flat_map(FxHashSet::from)
                .collect()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::EmittedOrder;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::types::PassedCall;

    struct OrderedCall;

    impl OrderedCall {
        const PROGRAM: &str = r#"
(defn keep-both! (numbers first second)
  (push! numbers (+ first second))
  second)
(def push-one! (rust "{0}.push({1})" (fn ((mut (vec int)) int) unit)))
(defn main ()
  (local v (vec 1))
  (local w (vec 1))
  (local total 0)
  (local add!
    (fn ((numbers (mut (vec int))) (added int))
      (push! numbers added)
      (set! total (+ total added))
      total))
  (local reads-nothing-lent (keep-both! (mut v) 1 2))
  (local reads-last (keep-both! (mut v) 1 (len v)))
  (local reads-in-the-middle (keep-both! (mut v) (len v) 2))
  (local template (push-one! (mut v) (len v)))
  (local calls-its-callee (add! (mut v) (add! (mut w) 1)))
  (println reads-nothing-lent reads-last reads-in-the-middle calls-its-callee))
"#;

        fn positions(call: &str) -> Vec<usize> {
            let source = LambdaSource::new(Self::PROGRAM);
            let call = PassedCall::of(source.bound(call)).expect("the value is a call");
            EmittedOrder::new(source.program()).positions(call)
        }
    }

    #[test]
    fn arguments_run_as_written_when_none_reads_a_lent_place() {
        assert_eq!(OrderedCall::positions("reads-nothing-lent"), [0, 1, 2]);
    }

    #[test]
    fn arguments_up_to_the_last_that_reads_a_lent_place_run_before_the_mut() {
        assert_eq!(OrderedCall::positions("reads-last"), [1, 2, 0]);
        assert_eq!(OrderedCall::positions("reads-in-the-middle"), [1, 0, 2]);
    }

    #[test]
    fn a_template_binds_none_of_its_arguments_first() {
        assert_eq!(OrderedCall::positions("template"), [0, 1]);
    }

    #[test]
    fn an_argument_that_calls_a_changing_callee_runs_before_the_mut() {
        assert_eq!(OrderedCall::positions("calls-its-callee"), [1, 0]);
    }
}
