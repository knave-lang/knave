use rustc_hash::FxHashSet;

use super::direct_loans::DirectLoans;
use super::direct_walk::DirectWalk;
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
    direct: DirectLoans<'p>,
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
            direct: DirectLoans::new(program, definitions),
        }
    }

    fn problems(&self) -> Diagnostics {
        let mut reported = FxHashSet::default();
        ProgramDefinitions::new(self.program)
            .judged_of_user()
            .filter(|definition| self.is_emitted(definition))
            .flat_map(|definition| self.functions_in(definition))
            .flat_map(|function| {
                [
                    self.temporaries_returned_by(function),
                    self.temporaries_lent_directly_by(function),
                ]
                .concat()
            })
            .filter(|temporary| reported.insert(*temporary))
            .map(DroppedValue::Temporary)
            .map(|dropped| OwnershipProblems::local_borrow(dropped.span(), &dropped))
            .collect()
    }

    fn is_emitted(&self, definition: &TypedDefinition) -> bool {
        !(self.program.ownership.reach.unreached).include(definition.binding)
    }

    fn functions_in(&self, definition: &'p TypedDefinition) -> Vec<ReturningFunction<'p>> {
        let closures = (NestedLambdas::inside(&definition.value, &self.program.templates.borrows)
            .with_owners()
            .into_iter())
        .filter(|(_, owner)| matches!(owner, ParameterOwner::Closure))
        .map(|(closure, _)| ReturningFunction::closure(closure));
        (ReturningFunction::of_definition(definition).into_iter())
            .chain(closures)
            .collect()
    }

    fn temporaries_lent_directly_by(&self, function: ReturningFunction<'p>) -> Vec<Span> {
        if !function.is_a_definition_of_one_type() {
            return Vec::new();
        }
        (function.lambda().body.tail().into_iter())
            .flat_map(|result| {
                DirectWalk::within(function.lambda(), &self.calls, &self.direct)
                    .temporaries_of(result)
            })
            .map(|temporary| temporary.span)
            .collect()
    }

    fn temporaries_returned_by(&self, function: ReturningFunction<'p>) -> Vec<Span> {
        (function.lambda().body.tail().into_iter())
            .flat_map(|result| {
                ReturnedWalk::within(function.lambda(), &self.calls, &self.values)
                    .temporaries_of(result)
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

        const TEMPORARY_BEHIND_THE_ITEMS_OF_A_NAME: &str = "
            (defn same (x) x)
            (defn chosen ((s (ref str)) (n int))
              (let (parts (split s (as-str (str n)))) (if (> n 1) (same parts) parts)))
            (defn main () (println (count (chosen \"a\" 1))))";

        const TEMPORARY_OF_A_LOOP: &str = "
            (defn tidy (s) (trim s))
            (defn main ()
              (println (loop (i 0) (if (> i 2) (tidy (as-str (str i))) (recur (+ i 1))))))";

        const CREATED: &str = "(tidy (as-str (str \"a\" n)))";

        fn counts_at_two_depths(function: impl Fn(usize) -> String) -> [usize; 2] {
            [2, 6].map(|depth| {
                let source = format!(
                    "(defn tidy (s) (trim s))
                    (type read-twice (where ((a copy) b) (fn (a (fn (a a) b)) b)))
                    (defn read-twice (value read) (read value value))
                    {}
                    (defn main () (println (chosen \"b\" 1)))",
                    function(depth)
                );
                Self::count_returned_by_definitions(&source)
            })
        }

        fn returning_nested(depth: usize, nest: impl Fn(String) -> String) -> String {
            let nested = (0..depth).fold(Self::CREATED.to_string(), |inner, _| nest(inner));
            format!("(defn chosen ((s (ref str)) (n int)) {nested})")
        }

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
    fn a_name_that_is_read_for_its_items_is_still_followed_as_a_value() {
        let source = ReturnedFixture::TEMPORARY_BEHIND_THE_ITEMS_OF_A_NAME;
        assert_eq!(ReturnedFixture::count_returned_by_definitions(source), 1);
    }

    #[test]
    fn an_argument_that_nested_calls_of_one_closure_read_is_followed_once() {
        let counts = ReturnedFixture::counts_at_two_depths(|depth| {
            let nested = (0..depth).fold(ReturnedFixture::CREATED.to_string(), |inner, _| {
                format!("(read-twice {inner} picked)")
            });
            format!(
                "(defn chosen ((s (ref str)) (n int))
                  (let (picked (fn (left right) (if (> n 1) left right)))
                    (if (> n 2) (read-twice s picked) {nested})))"
            )
        });
        assert_eq!(counts, [1, 1]);
    }

    #[test]
    fn a_loop_returns_nothing_from_its_function() {
        let source = ReturnedFixture::TEMPORARY_OF_A_LOOP;
        assert_eq!(ReturnedFixture::problem_count(source), 0);
    }

    #[test]
    fn an_argument_that_a_type_parameter_also_gives_back_is_followed_once() {
        let counts = ReturnedFixture::counts_at_two_depths(|depth| {
            ReturnedFixture::returning_nested(depth, |inner| format!("(max {inner} s)"))
        });
        assert_eq!(counts, [1, 1]);
    }

    #[test]
    fn an_argument_that_a_callback_also_gives_back_is_followed_once() {
        let counts = ReturnedFixture::counts_at_two_depths(|depth| {
            ReturnedFixture::returning_nested(depth, |inner| {
                format!("(reduce (vec s) {inner} (fn (kept _) kept))")
            })
        });
        assert_eq!(counts, [1, 1]);
    }

    #[test]
    fn an_argument_that_two_parameters_of_a_callback_read_is_followed_once() {
        let counts = ReturnedFixture::counts_at_two_depths(|depth| {
            ReturnedFixture::returning_nested(depth, |inner| {
                format!("(read-twice {inner} (fn (left right) (if (> n 1) left right)))")
            })
        });
        assert_eq!(counts, [1, 1]);
    }
}
