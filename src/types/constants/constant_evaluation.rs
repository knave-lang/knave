use rustc_hash::{FxHashMap, FxHashSet};

use super::ConstantIntegers;
use super::ConstantProblems;
use super::HeldValue;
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
            TypedExprKind::Call(callee, _) => {
                Self::push_reads_of_parts(value, steps);
                HeldValue::called_literal(callee)
                    .into_iter()
                    .flat_map(|lambda| lambda.body.expressions())
                    .for_each(|expr| Self::push_reads(expr, steps));
            }
            _ => Self::push_reads_of_parts(value, steps),
        }
    }

    fn push_reads_of_parts(value: &TypedExpr, steps: &mut Vec<Step>) {
        value
            .children()
            .into_iter()
            .for_each(|child| Self::push_reads(child, steps));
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
        const LITERAL_CHAIN_LENGTH: usize = 100;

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

        fn after(first: &str) -> Self {
            Self::new(&format!(
                "(def given (the (option int) none))
                 (def both (rust \"{{0}} && {{1}}\" (fn (bool bool) bool)))
                 (def leave (rust \"return Some({{0}})\" (fn (int) int)))
                 (def stop (rust \"return None\" int))
                 (def reached ((fn () {first} (some (/ 1 0)))))"
            ))
        }

        fn chain_of_called_literals() -> Self {
            let links: String = (1..=Self::LITERAL_CHAIN_LENGTH)
                .map(|link| format!("(def value-{link} ((fn () (+ value-{} 1))))\n", link - 1))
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
    fn a_called_literal_is_computed_after_what_its_body_reads() {
        let end = EvaluationFixture::LITERAL_CHAIN_LENGTH;
        assert_eq!(
            EvaluationFixture::chain_of_called_literals().integer(&format!("value-{end}")),
            ConstantInteger::Known((end as u128).into())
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
             (def written (the u8 (- 0 1)))
             (def stepped (do (local first 1) (local second (/ 1 0)) (+ first second)))",
        );
        assert_eq!(fixture.problem_count(), 5);
    }

    #[test]
    fn a_literal_that_is_called_where_it_stands_has_a_value() {
        let fixture = EvaluationFixture::new(
            "(def whole ((fn () (+ 2 3))))
             (def annotated ((the (fn () int) (fn () 5))))
             (def fails-first ((fn (n) 5) (/ 1 0)))
             (def built (((fn (n) (fn () n)) (/ 1 0))))",
        );
        for name in ["whole", "annotated"] {
            assert_eq!(
                fixture.integer(name),
                ConstantInteger::Known(5_u128.into()),
                "{name}"
            );
        }
        for name in ["fails-first", "built"] {
            assert_eq!(fixture.integer(name), ConstantInteger::Failed, "{name}");
        }
    }

    #[test]
    fn code_after_an_early_exit_is_no_problem() {
        for first in [
            "(try given)",
            "(if true (try given) 1)",
            "(if true 1 (try given))",
            "(match 1 (1 (try given)) (_ 2))",
            "(both true (> (try given) 0))",
            "(leave 1)",
            "((fn (n) n) (try given))",
            "stop",
        ] {
            let fixture = EvaluationFixture::after(first);
            assert_eq!(fixture.problem_count(), 0, "{first}");
        }
    }

    #[test]
    fn code_after_an_exit_from_another_function_is_a_problem() {
        for first in [
            "((fn () (some (try given))))",
            "(fn () (some (try given)))",
            "(if true 1 2)",
            "(if true (fn () (some (try given))) (fn () none))",
            "(match 1 (1 2) (_ 3))",
            "(both true false)",
        ] {
            let fixture = EvaluationFixture::after(first);
            assert_eq!(fixture.problem_count(), 1, "{first}");
        }
    }

    #[test]
    fn an_update_that_may_exit_reports_none_of_its_parts() {
        let fixture = EvaluationFixture::new(
            "(def given (the (option int) none))
             (def exits ((fn () (some (assoc (vec 1) (/ 1 0) (try given))))))
             (def stays (assoc (vec 1) (/ 1 0) 2))",
        );
        assert_eq!(fixture.integer("exits"), ConstantInteger::Unknown);
        assert_eq!(fixture.integer("stays"), ConstantInteger::Failed);
        assert_eq!(fixture.problem_count(), 1);
    }

    #[test]
    fn an_argument_that_may_exit_skips_the_body() {
        let fixture = EvaluationFixture::new(
            "(def given (the (option int) none))
             (def skipped ((fn () (some ((fn (n) (/ n (/ 1 0))) (try given))))))",
        );
        assert_eq!(fixture.problem_count(), 0);
    }

    #[test]
    fn a_template_that_repeats_an_argument_reports_it_once() {
        let fixture = EvaluationFixture::new(
            "(def twice (rust \"{0} + {0}\" (fn (int) int)))
             (def doubled (twice (/ 1 0)))",
        );
        assert_eq!(fixture.problem_count(), 1);
    }
}
