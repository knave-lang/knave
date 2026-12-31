use rustc_hash::FxHashSet;

use super::calls::ReturnedCalls;
use super::lent_to_result::LentToResult;
use super::nested_lambdas::NestedLambdas;
use super::temporary_holders::TemporaryHolders;
use super::values::{DirectLoans, ReturnedValues};
use super::walks::{DirectWalk, ReturnedWalk, ReturningFunction};
use crate::diagnostic::Diagnostics;
use crate::ownership::parameter_owner::ParameterOwner;
use crate::ownership::problems::OwnershipProblems;
use crate::types::{DefinitionTable, ProgramDefinitions, TypedDefinition, TypedExpr, TypedProgram};

pub struct ReturnedTemporaries<'p> {
    program: &'p TypedProgram,
    calls: ReturnedCalls<'p>,
    values: ReturnedValues<'p>,
    direct: DirectLoans<'p>,
    holders: TemporaryHolders<'p>,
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
            holders: TemporaryHolders::new(program, definitions),
        }
    }

    fn problems(&self) -> Diagnostics {
        let mut reported = FxHashSet::default();
        ProgramDefinitions::new(self.program)
            .judged_of_user()
            .filter(|definition| self.is_emitted(definition))
            .flat_map(|definition| self.functions_in(definition))
            .flat_map(|function| self.lent_to_the_result_of(function))
            .filter(|lent| reported.insert(lent.borrow))
            .map(|lent| OwnershipProblems::local_borrow(lent.borrow, &lent.dropped))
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

    fn lent_to_the_result_of(&self, function: ReturningFunction<'p>) -> Vec<LentToResult> {
        (self.temporaries_of(function).into_iter())
            .map(LentToResult::temporary)
            .chain(self.holders.lent_to_the_result_of(function))
            .collect()
    }

    fn temporaries_of(&self, function: ReturningFunction<'p>) -> Vec<&'p TypedExpr> {
        [
            self.walk_of(function).temporaries(),
            DirectWalk::of(function, &self.calls, &self.direct).temporaries(),
        ]
        .concat()
    }

    fn walk_of(&self, function: ReturningFunction<'p>) -> ReturnedWalk<'_, 'p> {
        ReturnedWalk::of(function, &self.calls, &self.values)
    }
}

#[cfg(test)]
mod tests {
    use super::{ReturnedTemporaries, ReturningFunction};
    use crate::ownership::OwnershipChecker;
    use crate::typed_fixtures::TypedSource;
    use crate::types::{DefinitionTable, InstantiationReport, ProgramDefinitions, TypedProgram};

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

        const TEMPORARY_THAT_A_FUNCTION_CREATES: &str = "
            (defn tidy (s) (trim s))
            (defn made () (str \"a\" 1))
            (defn labelled (x) (pair x (tidy (as-str (made)))))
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

        const TEMPORARY_BEHIND_AN_ITERATOR_THAT_A_NAMED_CALLBACK_READS: &str = "
            (type apply-to (where (a b) (fn (a (fn (a) b)) b)))
            (defn apply-to (value read) (read value))
            (type first-item (where (a) (fn ((iterator a)) a)))
            (defn first-item (items) (unwrap (reduce items (fn (kept _) kept))))
            (defn chosen ((n int)) (apply-to (split (as-str (str n)) \",\") first-item))
            (defn main () (println (chosen 1)))";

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
                    (type either (fn (str str) str))
                    (defn either (left right) (if (> 1 2) left right))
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
                .map(|function| returned.walk_of(function).temporaries().len())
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
    fn a_temporary_that_a_function_without_arguments_creates_is_a_problem() {
        let source = ReturnedFixture::TEMPORARY_THAT_A_FUNCTION_CREATES;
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
    fn an_argument_that_two_parameters_of_a_named_callback_read_is_followed_once() {
        let counts = ReturnedFixture::counts_at_two_depths(|depth| {
            ReturnedFixture::returning_nested(depth, |inner| format!("(read-twice {inner} either)"))
        });
        assert_eq!(counts, [1, 1]);
    }

    #[test]
    fn an_iterator_that_a_named_callback_reads_is_not_followed() {
        let source = ReturnedFixture::TEMPORARY_BEHIND_AN_ITERATOR_THAT_A_NAMED_CALLBACK_READS;
        assert_eq!(ReturnedFixture::count_returned_by_definitions(source), 0);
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
