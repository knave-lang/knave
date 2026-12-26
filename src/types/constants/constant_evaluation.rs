use rustc_hash::{FxHashMap, FxHashSet};

use super::ConstantIntegers;
use super::ConstantProblems;
use super::ValueEvaluation;
use crate::core::BindingId;
use crate::diagnostic::Diagnostics;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub struct ConstantEvaluation<'p> {
    program: &'p TypedProgram,
    values: FxHashMap<BindingId, &'p TypedExpr>,
    begun: FxHashSet<BindingId>,
    integers: ConstantIntegers,
    problems: Diagnostics,
}

enum Step {
    Begin(BindingId),
    Settle(BindingId),
}

impl<'p> ConstantEvaluation<'p> {
    pub fn of(program: &'p TypedProgram) -> (ConstantIntegers, Diagnostics) {
        let mut evaluation = Self {
            program,
            values: Self::computed_values(program),
            begun: FxHashSet::default(),
            integers: ConstantIntegers::default(),
            problems: Diagnostics::default(),
        };
        let definitions: Vec<BindingId> = evaluation.values.keys().copied().collect();
        for definition in definitions {
            evaluation.settle_with_what_it_reads(definition);
        }
        (evaluation.integers, evaluation.problems)
    }

    fn computed_values(program: &TypedProgram) -> FxHashMap<BindingId, &TypedExpr> {
        program
            .modules
            .iter()
            .flat_map(|module| &module.definitions)
            .filter(|definition| {
                !matches!(
                    definition.value.kind,
                    TypedExprKind::Fn(_) | TypedExprKind::Leaf(TypedLeaf::Rust(_))
                )
            })
            .map(|definition| (definition.binding, &definition.value))
            .collect()
    }

    fn settle_with_what_it_reads(&mut self, definition: BindingId) {
        let mut steps = vec![Step::Begin(definition)];
        while let Some(step) = steps.pop() {
            match step {
                Step::Settle(binding) => self.settle(binding),
                Step::Begin(binding) => {
                    if let Some(value) = self.values.get(&binding)
                        && self.begun.insert(binding)
                    {
                        steps.push(Step::Settle(binding));
                        Self::push_reads(value, &mut steps);
                    }
                }
            }
        }
    }

    fn push_reads(value: &TypedExpr, steps: &mut Vec<Step>) {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(read, _)) => steps.push(Step::Begin(*read)),
            TypedExprKind::Fn(_) => {}
            _ => value
                .children()
                .into_iter()
                .for_each(|child| Self::push_reads(child, steps)),
        }
    }

    fn settle(&mut self, definition: BindingId) {
        let evaluation = ValueEvaluation::new(self.program, &self.integers);
        let (integer, failures) = evaluation.run(self.values[&definition]);
        self.integers.settle(definition, integer);
        let name = self.program.bindings.get(definition).name();
        self.problems.extend(
            failures
                .iter()
                .map(|failure| ConstantProblems::failed(name, failure))
                .collect(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::ConstantEvaluation;
    use crate::types::constants::ConstantInteger;
    use crate::types::typed_program_fixture::TypedProgramFixture;

    struct EvaluationFixture {
        typed: TypedProgramFixture,
    }

    impl EvaluationFixture {
        const CHAIN_LENGTH: usize = 20_000;

        fn new(definitions: &str) -> Self {
            Self {
                typed: TypedProgramFixture::new(&format!("{definitions}\n(defn main () (do))")),
            }
        }

        fn chain() -> Self {
            let links: String = (1..=Self::CHAIN_LENGTH)
                .map(|link| format!("(def value-{link} (+ value-{} 1))\n", link - 1))
                .collect();
            Self::new(&format!("(def value-0 0)\n{links}"))
        }

        fn integer(&self, name: &str) -> ConstantInteger {
            let (integers, _) = ConstantEvaluation::of(self.typed.program());
            integers.of(self.typed.definition(name).binding)
        }

        fn problem_count(&self) -> usize {
            let (_, problems) = ConstantEvaluation::of(self.typed.program());
            problems.len()
        }
    }

    #[test]
    fn the_end_of_a_long_chain_has_a_known_value() {
        let end = i128::try_from(EvaluationFixture::CHAIN_LENGTH).expect("a small length");
        assert_eq!(
            EvaluationFixture::chain().integer(&format!("value-{end}")),
            ConstantInteger::Known(end.into())
        );
    }

    #[test]
    fn a_definition_that_reads_a_failed_one_fails_without_a_second_problem() {
        let fixture = EvaluationFixture::new(
            "(def over (+ 9223372036854775807 1))\n(def after (* (- over) 2))\n(def held (vec-of after))\n(defn vec-of (item) item)",
        );
        assert_eq!(fixture.integer("after"), ConstantInteger::Failed);
        assert_eq!(fixture.integer("held"), ConstantInteger::Failed);
        assert_eq!(fixture.problem_count(), 1);
    }

    #[test]
    fn arithmetic_over_an_unknown_value_is_unknown_and_no_problem() {
        let fixture = EvaluationFixture::new(
            "(defn same (item) item)
             (def right (+ 9223372036854775807 (same 1)))
             (def left (/ (same 1) 0))
             (def negated (- (same 1)))
             (def opposite (not true))",
        );
        for name in ["right", "left", "negated", "opposite"] {
            assert_eq!(fixture.integer(name), ConstantInteger::Unknown, "{name}");
        }
        assert_eq!(fixture.problem_count(), 0);
    }

    #[test]
    fn a_form_fails_only_when_a_part_that_always_runs_fails() {
        let fixture = EvaluationFixture::new(
            "(def chosen (if true 1 2))
             (def refused (if (> (/ 1 0) 0) 1 2))",
        );
        assert_eq!(fixture.integer("chosen"), ConstantInteger::Unknown);
        assert_eq!(fixture.integer("refused"), ConstantInteger::Failed);
    }

    #[test]
    fn each_operation_that_fails_is_a_problem() {
        let fixture = EvaluationFixture::new("(def sum (+ (/ 1 0) (* 9223372036854775807 2)))");
        assert_eq!(fixture.problem_count(), 2);
    }

    #[test]
    fn code_that_may_not_run_is_no_problem() {
        let fixture = EvaluationFixture::new(
            "(def both (rust \"{0} && {1}\" (fn (bool bool) bool)))
             (def first-of (rust \"{0}\" (fn (int int) int)))
             (def stopped (both false (> (/ 1 0) 0)))
             (def left (first-of 1 (/ 1 0)))
             (def chosen (if true 1 (/ 1 0)))
             (def matched (match 1 (1 2) (_ (/ 1 0))))
             (def later (fn () (/ 1 0)))
             (def held (vec-of (fn () (/ 1 0))))
             (defn vec-of (item) item)
             (def shown (infer (/ 1 0)))",
        );
        assert_eq!(fixture.problem_count(), 0);
    }

    #[test]
    fn code_that_always_runs_is_a_problem() {
        let fixture = EvaluationFixture::new(
            "(def both (rust \"{0} && {1}\" (fn (bool bool) bool)))
             (def started (both (> (/ 1 0) 0) false))
             (def tested (if (> (/ 1 0) 0) 1 2))
             (def matched (match (/ 1 0) (1 2) (_ 3)))
             (def written (the u8 (- 0 1)))",
        );
        assert_eq!(fixture.problem_count(), 4);
    }
}
