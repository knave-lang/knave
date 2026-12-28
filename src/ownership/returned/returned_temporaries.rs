use rustc_hash::FxHashSet;

use super::nested_lambdas::NestedLambdas;
use super::returned_calls::ReturnedCalls;
use super::returned_values::ReturnedValues;
use super::returned_walk::ReturnedWalk;
use super::returning_function::ReturningFunction;
use crate::diagnostic::Diagnostics;
use crate::ownership::dropped_value::DroppedValue;
use crate::ownership::parameter_owner::ParameterOwner;
use crate::ownership::problems::OwnershipProblems;
use crate::source::Span;
use crate::types::{DefinitionTable, ProgramDefinitions, TypedDefinition, TypedProgram};

pub struct ReturnedTemporaries<'p> {
    program: &'p TypedProgram,
    calls: ReturnedCalls<'p>,
    values: ReturnedValues<'p>,
}

impl<'p> ReturnedTemporaries<'p> {
    pub fn check(mut program: TypedProgram) -> Result<TypedProgram, Diagnostics> {
        let mut problems =
            ReturnedTemporaries::of(&program, &DefinitionTable::of(&program)).problems();
        if problems.is_empty() {
            return Ok(program);
        }
        problems.extend(std::mem::take(&mut program.warnings));
        Err(problems)
    }

    fn of(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            program,
            calls: ReturnedCalls::new(program, definitions),
            values: ReturnedValues::new(program, definitions),
        }
    }

    fn problems(&self) -> Diagnostics {
        let mut reported = FxHashSet::default();
        ProgramDefinitions::new(self.program)
            .judged_of_user()
            .filter(|definition| self.is_emitted(definition))
            .flat_map(Self::functions_in)
            .flat_map(|function| self.temporaries_returned_by(function))
            .filter(|temporary| reported.insert(*temporary))
            .map(DroppedValue::Temporary)
            .map(|dropped| OwnershipProblems::local_borrow(dropped.span(), &dropped))
            .collect()
    }

    fn is_emitted(&self, definition: &TypedDefinition) -> bool {
        !(self.program.ownership.reach.unreached).include(definition.binding)
    }

    fn functions_in(definition: &TypedDefinition) -> Vec<ReturningFunction<'_>> {
        let closures = (NestedLambdas::inside(&definition.value)
            .with_owners()
            .into_iter())
        .filter(|(_, owner)| !matches!(owner, ParameterOwner::Loop))
        .map(|(closure, _)| ReturningFunction::closure(closure));
        (ReturningFunction::of_definition(definition).into_iter())
            .chain(closures)
            .collect()
    }

    fn temporaries_returned_by(&self, function: ReturningFunction<'p>) -> Vec<Span> {
        (function.lambda.body.tail().into_iter())
            .filter(|result| self.values.may_return_a_borrow(result))
            .flat_map(|result| {
                ReturnedWalk::within(function, &self.calls, &self.values).temporaries_of(result)
            })
            .map(|temporary| temporary.span)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{ReturnedTemporaries, ReturningFunction};
    use crate::ownership::OwnershipChecker;
    use crate::types::{
        DefinitionTable, InstantiationReport, ProgramDefinitions, TypedProgram, TypedSource,
    };

    struct ReturnedFixture;

    impl ReturnedFixture {
        const TEMPORARY_BESIDE_A_NUMBER: &str = "
            (defn tidy (s) (trim s))
            (defn labelled ((x int)) (pair x (tidy (as-str (str \"a\" 1)))))
            (defn main () (println (first (labelled 1))))";

        const TEMPORARY_BESIDE_ANY_VALUE: &str = "
            (defn tidy (s) (trim s))
            (defn labelled (x) (pair x (tidy (as-str (str \"a\" 1)))))
            (defn main ()
              (println (first (labelled 1)))
              (println (first (labelled \"b\"))))";

        const TEMPORARY_READ_TWICE_BY_EACH_NAME: &str = "
            (defn tidy (s) (trim s))
            (defn pick ((a (ref str)) (b (ref str))) (if (> (len a) 1) a b))
            (defn chosen ((n int))
              (let (a (tidy (as-str (str \"a\" n))) b (pick a a) c (pick b b) d (pick c c)) d))
            (defn main () (println (chosen 1)))";

        const TEMPORARY_OF_A_CLOSURE_CALLED_TWICE: &str = "
            (defn tidy (s) (trim s))
            (defn chosen ((n int))
              (let (made (fn (m) (tidy (as-str (str \"a\" m))))) (if (> n 1) (made 1) (made 2))))
            (defn main () (println (chosen 1)))";

        const TEMPORARY_OF_A_LOOP: &str = "
            (defn tidy (s) (trim s))
            (defn main ()
              (println (loop (i 0) (if (> i 2) (tidy (as-str (str i))) (recur (+ i 1))))))";

        fn problem_count(source: &str) -> usize {
            let program = Self::owned(source);
            ReturnedTemporaries::of(&program, &DefinitionTable::of(&program))
                .problems()
                .into_iter()
                .count()
        }

        fn count_returned_by_definitions(source: &str) -> usize {
            let program = Self::owned(source);
            let definitions = DefinitionTable::of(&program);
            let returned = ReturnedTemporaries::of(&program, &definitions);
            ProgramDefinitions::new(&program)
                .judged_of_user()
                .filter_map(ReturningFunction::of_definition)
                .map(|function| returned.temporaries_returned_by(function).len())
                .sum()
        }

        fn owned(source: &str) -> TypedProgram {
            let mut program = TypedSource::expand(source).typed();
            OwnershipChecker::waived(&mut program, &InstantiationReport::default());
            program
        }
    }

    #[test]
    fn a_returned_temporary_of_a_function_of_one_type_is_a_problem() {
        let source = ReturnedFixture::TEMPORARY_BESIDE_A_NUMBER;
        assert_eq!(ReturnedFixture::problem_count(source), 1);
    }

    #[test]
    fn a_returned_temporary_of_a_function_of_any_type_is_a_problem() {
        let source = ReturnedFixture::TEMPORARY_BESIDE_ANY_VALUE;
        assert_eq!(ReturnedFixture::problem_count(source), 1);
    }

    #[test]
    fn a_name_that_the_result_reads_many_times_is_followed_once() {
        let source = ReturnedFixture::TEMPORARY_READ_TWICE_BY_EACH_NAME;
        assert_eq!(ReturnedFixture::count_returned_by_definitions(source), 1);
    }

    #[test]
    fn a_closure_that_the_result_calls_many_times_is_followed_once() {
        let source = ReturnedFixture::TEMPORARY_OF_A_CLOSURE_CALLED_TWICE;
        assert_eq!(ReturnedFixture::count_returned_by_definitions(source), 1);
    }

    #[test]
    fn a_loop_returns_nothing_from_its_function() {
        let source = ReturnedFixture::TEMPORARY_OF_A_LOOP;
        assert_eq!(ReturnedFixture::problem_count(source), 0);
    }
}
