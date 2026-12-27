use rustc_hash::FxHashSet;

use super::covered_functions::CoveredFunctions;
use super::generic_returns::GenericReturns;
use super::generic_stores::GenericStores;
use super::parameter_ties::ParameterTies;
use super::reference_walk::ReferenceWalk;
use super::stored_arguments::Store;
use crate::core::BindingId;
use crate::types::{Regions, ResultRegions, TypeLifetimes, TypedBinder, TypedLambda, TypedProgram};

pub(super) struct TiedParameters<'a> {
    program: &'a TypedProgram,
    functions: &'a CoveredFunctions<'a>,
    regions: &'a Regions,
    lending_content_alone: FxHashSet<BindingId>,
}

impl<'a> TiedParameters<'a> {
    pub(super) fn new(
        program: &'a TypedProgram,
        functions: &'a CoveredFunctions<'a>,
        regions: &'a Regions,
    ) -> Self {
        Self {
            program,
            functions,
            regions,
            lending_content_alone: FxHashSet::default(),
        }
    }

    pub(super) fn lending_content_alone_in<'l>(
        mut self,
        borrowing: &[&'l TypedLambda],
    ) -> Vec<(&'l TypedLambda, FxHashSet<BindingId>)> {
        let mut assumed: Vec<_> = (borrowing.iter())
            .map(|lambda| (*lambda, self.assumed_in(lambda)))
            .filter(|(_, parameters)| !parameters.is_empty())
            .collect();
        for (_, parameters) in &assumed {
            self.lending_content_alone.extend(parameters);
        }
        while self.tie_lent_references(&assumed) {}
        for (_, parameters) in &mut assumed {
            parameters.retain(|parameter| self.lending_content_alone.contains(parameter));
        }
        assumed
    }

    fn assumed_in(&self, lambda: &TypedLambda) -> FxHashSet<BindingId> {
        let referring: Vec<BindingId> = (lambda.params.iter())
            .filter(|parameter| self.refers_to_a_borrow(parameter))
            .map(|parameter| parameter.binding)
            .collect();
        if referring.is_empty() {
            return FxHashSet::default();
        }
        let sharing = ResultRegions::of(self.regions, lambda).sharing();
        (referring.into_iter())
            .filter(|parameter| sharing.contains(parameter))
            .collect()
    }

    fn refers_to_a_borrow(&self, parameter: &TypedBinder) -> bool {
        parameter.ty.is_reference()
            && self.program.type_holds_borrow(parameter.ty.referent())
            && !TypeLifetimes::of(&parameter.ty).names_written()
    }

    fn tie_lent_references(&mut self, assumed: &[(&TypedLambda, FxHashSet<BindingId>)]) -> bool {
        let known = self.lending_content_alone.len();
        for (lambda, parameters) in assumed {
            let open: FxHashSet<BindingId> = (parameters
                .intersection(&self.lending_content_alone)
                .copied())
            .collect();
            for lent in ReferenceWalk::references_out_of(lambda, self, &open) {
                self.lending_content_alone.remove(&lent);
            }
        }
        self.lending_content_alone.len() < known
    }

    fn parameter(&self, function: BindingId, position: usize) -> Option<&'a TypedBinder> {
        self.functions.lambda(function)?.params.get(position)
    }

    fn shares_the_result(&self, function: BindingId, parameter: &TypedBinder) -> bool {
        (self.functions.lambda(function)).is_some_and(|lambda| {
            let sharing = ResultRegions::of(self.regions, lambda).sharing();
            sharing.contains(&parameter.binding)
        })
    }

    fn returns_the_generic_part(&self, function: BindingId, parameter: &TypedBinder) -> bool {
        (self.functions.definition(function)).is_some_and(|definition| {
            GenericReturns::of(self.program, definition).include(&parameter.ty)
        })
    }

    fn returns_only_the_referent(&self, function: BindingId, parameter: &TypedBinder) -> bool {
        parameter.ty.is_reference()
            && !self.shares_the_result(function, parameter)
            && self.returns_the_generic_part(function, parameter)
    }
}

impl ParameterTies for TiedParameters<'_> {
    fn program(&self) -> &TypedProgram {
        self.program
    }

    fn know(&self, function: BindingId) -> bool {
        self.functions.lambda(function).is_some()
    }

    fn may_return(&self, function: BindingId, position: usize) -> bool {
        (self.parameter(function, position)).is_none_or(|parameter| {
            self.shares_the_result(function, parameter)
                || self.returns_the_generic_part(function, parameter)
        })
    }

    fn lends_content_alone(&self, function: BindingId, position: usize) -> bool {
        self.parameter(function, position).is_some_and(|parameter| {
            self.lending_content_alone.contains(&parameter.binding)
                || self.returns_only_the_referent(function, parameter)
        })
    }

    fn stores_of(&self, function: BindingId) -> Vec<Store> {
        let Some(lambda) = self.functions.lambda(function) else {
            return Vec::new();
        };
        let stored = self.regions.stored(lambda);
        let positions_in = |parameters: &FxHashSet<BindingId>| -> Vec<usize> {
            (lambda.params.iter().enumerate())
                .filter(|(_, parameter)| parameters.contains(&parameter.binding))
                .map(|(position, _)| position)
                .collect()
        };
        let values = positions_in(&stored.values);
        let generic = GenericStores::of(lambda).positions();
        (positions_in(&stored.targets).into_iter())
            .flat_map(|target| {
                values.iter().map(move |value| Store {
                    target,
                    value: *value,
                })
            })
            .chain(generic)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::checked_program::CheckedProgram;
    use crate::types::ParameterRole;

    struct TiesFixture {
        checked: CheckedProgram,
    }

    impl TiesFixture {
        fn of(definitions: &str) -> Self {
            Self {
                checked: CheckedProgram::of(&format!(
                    "{definitions}
                     (defn main ()
                       (let (option (some \"a\"))
                         (prn (probe! option (some \"b\") 1))))"
                )),
            }
        }

        fn lending_content_alone(&self, function: &str) -> Vec<&str> {
            let lambda = self.checked.lambda(function);
            let regions = &self.checked.program().ownership.regions;
            let alone = regions.of(ParameterRole::LendsContentAlone, lambda);
            self.checked.parameter_names(lambda, &alone)
        }
    }

    #[test]
    fn a_returned_copy_of_held_text_lends_only_that_text() {
        let ties = TiesFixture::of(
            "(type text-of (fn ((ref (option (ref str)))) (ref str)))
             (defn text-of (held) (match held ((some text) text) (none \"none\")))
             (defn probe! (place next _) (set! place next) (text-of place))",
        );
        assert_eq!(ties.lending_content_alone("text-of"), ["held"]);
        assert_eq!(ties.lending_content_alone("probe!"), ["place"]);
    }

    #[test]
    fn a_returned_borrow_lends_the_parameter() {
        let ties = TiesFixture::of("(defn probe! (place next _) (set! place next) (ref place))");
        assert!(ties.lending_content_alone("probe!").is_empty());
    }

    #[test]
    fn a_borrow_that_a_later_callee_returns_lends_the_parameter_of_each_caller() {
        let ties = TiesFixture::of(
            "(defn probe! (place next rounds)
               (set! place next)
               (if (> rounds 0) (again! place next (- rounds 1)) (ref place)))
             (defn again! (place next rounds)
               (set! place next)
               (probe! place next rounds))",
        );
        assert!(ties.lending_content_alone("probe!").is_empty());
        assert!(ties.lending_content_alone("again!").is_empty());
    }

    #[test]
    fn a_parameter_that_the_result_does_not_share_lends_nothing() {
        let ties = TiesFixture::of(
            "(type present (fn ((ref (option (ref str)))) bool))
             (defn present (held) (match held ((some _) true) (none false)))
             (defn probe! (place next _) (set! place next) (present place))",
        );
        assert!(ties.lending_content_alone("present").is_empty());
    }

    #[test]
    fn a_parameter_with_a_written_lifetime_lends_as_written() {
        let ties = TiesFixture::of(
            "(type text-of (where ('a) (fn ((ref 'a (option (ref 'a str)))) (ref 'a str))))
             (defn text-of (held) (match held ((some text) text) (none \"none\")))
             (defn probe! (place next _) (set! place next) (text-of place))",
        );
        assert!(ties.lending_content_alone("text-of").is_empty());
    }

    #[test]
    fn a_borrow_inside_a_returned_value_lends_the_parameter() {
        let ties =
            TiesFixture::of("(defn probe! (place next _) (set! place next) (some (ref place)))");
        assert!(ties.lending_content_alone("probe!").is_empty());
    }

    #[test]
    fn a_callee_that_returns_its_reference_lends_the_argument() {
        let ties = TiesFixture::of(
            "(type same (fn ((ref (option (ref str)))) (ref (option (ref str)))))
             (defn same (held) held)
             (defn probe! (place next _) (set! place next) (same place))",
        );
        assert!(ties.lending_content_alone("probe!").is_empty());
    }

    #[test]
    fn a_callee_that_takes_a_copy_lends_only_the_held_text() {
        let ties = TiesFixture::of(
            "(type held-text (fn ((option (ref str))) (ref str)))
             (defn held-text (held) (match held ((some text) text) (none \"none\")))
             (defn probe! (place next _) (set! place next) (held-text (deref place)))",
        );
        assert_eq!(ties.lending_content_alone("probe!"), ["place"]);
    }

    #[test]
    fn a_callee_that_returns_an_owned_argument_lends_what_the_argument_holds() {
        let ties = TiesFixture::of(
            "(type same (fn ((option (ref (option (ref str))))) (option (ref (option (ref str))))))
             (defn same (held) held)
             (defn probe! (place next _) (set! place next) (same (some (ref place))))",
        );
        assert!(ties.lending_content_alone("probe!").is_empty());
    }

    #[test]
    fn a_written_borrow_of_an_argument_lends_only_the_held_text() {
        let ties = TiesFixture::of(
            "(type text-of (fn ((ref (option (ref str)))) (ref str)))
             (defn text-of (held) (match held ((some text) text) (none \"none\")))
             (defn probe! (place next _) (set! place next) (text-of (ref place)))",
        );
        assert_eq!(ties.lending_content_alone("probe!"), ["place"]);
    }

    #[test]
    fn a_value_that_holds_no_borrow_lends_nothing() {
        let ties = TiesFixture::of(
            "(type present (fn ((ref (option (ref str)))) bool))
             (defn present (held) (match held ((some _) true) (none false)))
             (type text-of (fn ((ref (option (ref str)))) (ref str)))
             (defn text-of (held) (match held ((some text) text) (none \"none\")))
             (defn probe! (place next _) (set! place next) (pair (present place) (text-of place)))",
        );
        assert_eq!(ties.lending_content_alone("probe!"), ["place"]);
    }

    #[test]
    fn a_borrow_stored_beside_another_value_lends_the_parameter() {
        let ties = TiesFixture::of(
            "(defn probe! (place next _)
             (set! place next)
             (let (kept (vec)) (prn (do (push! kept (ref place)) 1)) kept))",
        );
        assert!(ties.lending_content_alone("probe!").is_empty());
    }

    #[test]
    fn a_callee_that_stores_nothing_keeps_the_argument_apart() {
        let ties = TiesFixture::of(
            "(type show! (fn ((mut (vec (ref (option (ref str))))) (ref (option (ref str)))) unit))
             (defn show! (kept held) (prn held) (set! kept (vec)))
             (type text-of (fn ((ref (option (ref str)))) (ref str)))
             (defn text-of (held) (match held ((some text) text) (none \"none\")))
             (defn probe! (place next _)
             (set! place next)
             (let (kept (vec)) (show! kept place) (pair kept (text-of place))))",
        );
        assert_eq!(ties.lending_content_alone("probe!"), ["place"]);
    }

    #[test]
    fn a_callee_that_stores_its_argument_lends_the_parameter() {
        let ties = TiesFixture::of(
            "(type keep! (where ('a) (fn ((mut (vec (ref 'a (option (ref 'a str))))) (ref 'a (option (ref 'a str)))) unit)))
             (defn keep! (kept held) (push! kept held))
             (defn probe! (place next _)
             (set! place next)
             (let (kept (vec)) (keep! kept (ref place)) kept))",
        );
        assert!(ties.lending_content_alone("probe!").is_empty());
    }

    #[test]
    fn a_borrow_that_a_loop_hands_on_lends_the_parameter() {
        let ties = TiesFixture::of(
            "(defn probe! (place next _)
             (set! place next)
             (let (held none last none)
             (for-each (iter (vec 1 2)) (fn (_) (set! last held) (set! held (some (ref place)))))
             last))",
        );
        assert!(ties.lending_content_alone("probe!").is_empty());
    }

    #[test]
    fn a_reassigned_parameter_lends_its_reference() {
        let ties = TiesFixture::of(
            "(type last-text (fn ((ref (option (ref str))) (ref (option (ref str))) int) (ref str)))
             (defn last-text (held other count) (if (> count 0) (recur other held (- count 1)) (match held ((some text) text) (none \"none\"))))
             (defn probe! (place next _) (set! place next) (last-text place place 1))",
        );
        assert!(ties.lending_content_alone("last-text").is_empty());
    }

    #[test]
    fn a_comparison_of_the_parameter_lends_only_the_held_text() {
        let ties = TiesFixture::of(
            "(type text-of (fn ((ref (option (ref str)))) (ref str)))
             (defn text-of (held) (match held ((some text) text) (none \"none\")))
             (defn probe! (place next _)
               (let (same (= (deref place) next))
                 (set! place next)
                 (pair (= (deref place) next) (text-of place))))",
        );
        assert_eq!(ties.lending_content_alone("probe!"), ["place"]);
    }

    #[test]
    fn a_borrow_stored_inside_an_argument_lends_the_parameter() {
        let ties = TiesFixture::of(
            "(type counted (fn (int) int))
             (defn counted (count) (+ count 1))
             (defn probe! (place next _)
               (set! place next)
               (let (kept (vec) count (counted (do (push! kept (ref place)) 1)))
                 (prn count)
                 kept))",
        );
        assert!(ties.lending_content_alone("probe!").is_empty());
    }

    #[test]
    fn a_callee_that_takes_the_place_by_value_lends_only_the_held_text() {
        let ties = TiesFixture::of(
            "(type held-text (fn ((option (ref str))) (ref str)))
             (defn held-text (held) (match held ((some text) text) (none \"none\")))
             (defn probe! (place next _) (set! place next) (held-text place))",
        );
        assert_eq!(ties.lending_content_alone("probe!"), ["place"]);
    }

    #[test]
    fn a_borrow_that_a_generic_callee_stores_lends_the_parameter() {
        let ties = TiesFixture::of(
            "(defn put! (target value) (set! target value))
             (defn probe! (place next _)
               (set! place next)
               (let (kept none count 1)
                 (put! count 2)
                 (put! kept (some (ref place)))
                 kept))",
        );
        assert!(ties.lending_content_alone("probe!").is_empty());
    }

    #[test]
    fn a_borrow_that_a_later_round_of_a_loop_reads_lends_the_parameter() {
        let ties = TiesFixture::of(
            "(defn probe! (place next _)
               (set! place next)
               (loop (n 0 last none held none)
                 (if (> n 3) last (recur (+ n 1) held (some (ref place))))))",
        );
        assert!(ties.lending_content_alone("probe!").is_empty());
    }

    #[test]
    fn a_borrow_that_a_loop_starts_with_lends_the_parameter() {
        let ties = TiesFixture::of(
            "(defn probe! (place next _)
               (set! place next)
               (loop (n 0 held (some (ref place)))
                 (if (> n 3) held (recur (+ n 1) held))))",
        );
        assert!(ties.lending_content_alone("probe!").is_empty());
    }

    #[test]
    fn a_borrow_that_a_called_closure_returns_lends_the_parameter() {
        let ties = TiesFixture::of(
            "(defn probe! (place next _)
               (set! place next)
               (let (make (fn (_) (ref place))) (make 1)))",
        );
        assert!(ties.lending_content_alone("probe!").is_empty());
    }

    #[test]
    fn a_loop_that_returns_the_held_text_lends_only_that_text() {
        let ties = TiesFixture::of(
            "(type text-of (fn ((ref (option (ref str)))) (ref str)))
             (defn text-of (held) (match held ((some text) text) (none \"none\")))
             (defn probe! (place next _)
               (set! place next)
               (loop (n 0 last \"none\")
                 (if (> n 3) last (recur (+ n 1) (text-of place)))))",
        );
        assert_eq!(ties.lending_content_alone("probe!"), ["place"]);
    }

    #[test]
    fn a_foreign_test_of_the_parameter_lends_only_the_held_text() {
        let ties = TiesFixture::of(
            "(def present (rust \"Option::is_some({0})\" (fn ((ref (option (ref str)))) bool)))
             (type text-of (fn ((ref (option (ref str)))) (ref str)))
             (defn text-of (held) (match held ((some text) text) (none \"none\")))
             (defn probe! (place next _)
               (set! place next)
               (pair (present (ref place)) (text-of place)))",
        );
        assert_eq!(ties.lending_content_alone("probe!"), ["place"]);
    }

    #[test]
    fn a_borrow_of_a_value_that_holds_the_parameter_lends_it() {
        let ties = TiesFixture::of(
            "(type inner (fn ((ref (option (ref (option (ref str)))))) (option (ref (option (ref str))))))
             (defn inner (held) (deref held))
             (defn probe! (place next _)
               (set! place next)
               (let (kept (ref (some (ref place)))) (inner kept)))",
        );
        assert!(ties.lending_content_alone("probe!").is_empty());
    }

    #[test]
    fn a_borrow_stored_inside_a_nested_argument_lends_the_parameter() {
        let ties = TiesFixture::of(
            "(type counted (fn (int) int))
             (defn counted (count) (+ count 1))
             (type text-of (fn ((ref (option (ref str)))) (ref str)))
             (defn text-of (held) (match held ((some text) text) (none \"none\")))
             (defn probe! (place next _)
               (set! place next)
               (let (kept (vec) count (counted (do (push! kept (ref place)) 1)))
                 (prn count)
                 (pair kept (text-of place))))",
        );
        assert!(ties.lending_content_alone("probe!").is_empty());
    }

    #[test]
    fn a_borrow_that_a_loop_starts_with_and_stores_lends_the_parameter() {
        let ties = TiesFixture::of(
            "(type text-of (fn ((ref (option (ref str)))) (ref str)))
             (defn text-of (held) (match held ((some text) text) (none \"none\")))
             (defn probe! (place next _)
               (set! place next)
               (let (kept (vec))
                 (loop (n 0 held (some (ref place)))
                   (push! kept held)
                   (if (> n 3) n (recur (+ n 1) held)))
                 (pair kept (text-of place))))",
        );
        assert!(ties.lending_content_alone("probe!").is_empty());
    }

    #[test]
    fn a_closure_that_clones_the_parameter_lends_only_the_held_text() {
        let ties = TiesFixture::of(
            "(defn probe! ((place (mut (option (ref str)))) next _)
               (set! place next)
               (let (copy (fn () (clone place))) (copy)))",
        );
        assert_eq!(ties.lending_content_alone("probe!"), ["place"]);
    }

    #[test]
    fn a_clone_of_a_borrow_of_the_parameter_lends_only_the_held_text() {
        let ties = TiesFixture::of(
            "(defn probe! ((place (mut (option (ref str)))) next _)
               (set! place next)
               (let (lent (ref place)) (clone lent)))",
        );
        assert_eq!(ties.lending_content_alone("probe!"), ["place"]);
    }

    #[test]
    fn a_clone_of_a_value_that_holds_the_parameter_lends_it() {
        let ties = TiesFixture::of(
            "(defn probe! (place (next (option (ref str))) _)
               (set! place next)
               (let (lent (ref (some (ref place)))) (clone lent)))",
        );
        assert!(ties.lending_content_alone("probe!").is_empty());
    }

    #[test]
    fn a_callee_that_returns_a_borrow_behind_another_lends_the_parameter() {
        let ties = TiesFixture::of(
            "(type inner (fn ((ref (ref (option (ref str))))) (ref (option (ref str)))))
             (defn inner (held) (deref held))
             (type same (fn ((ref (option (ref str)))) (ref (option (ref str)))))
             (defn same (held) (inner (ref held)))
             (defn probe! (place next _) (set! place next) (same place))",
        );
        assert!(ties.lending_content_alone("same").is_empty());
    }

    #[test]
    fn a_closure_read_through_another_local_lends_the_parameter() {
        let ties = TiesFixture::of(
            "(defn probe! (place (next (option (ref str))) _)
               (set! place next)
               (let (lend (fn () (ref place)) other lend) (other)))",
        );
        assert!(ties.lending_content_alone("probe!").is_empty());
    }

    #[test]
    fn a_clone_through_another_local_lends_what_the_borrow_holds() {
        let ties = TiesFixture::of(
            "(defn probe! (place (next (option (ref str))) _)
               (set! place next)
               (let (lent (ref (some (ref place))) other lent) (clone other)))",
        );
        assert!(ties.lending_content_alone("probe!").is_empty());
    }

    #[test]
    fn a_closure_that_returns_a_borrow_lends_the_parameter() {
        let ties = TiesFixture::of(
            "(defn probe! (place (next (option (ref str))) _)
               (set! place next)
               (let (lend (fn () (ref place))) (lend)))",
        );
        assert!(ties.lending_content_alone("probe!").is_empty());
    }

    #[test]
    fn a_generic_callee_that_returns_its_argument_lends_the_parameter() {
        let ties = TiesFixture::of(
            "(defn hold (item) (some item))
             (type show (fn ((ref (option (ref str)))) (option (ref (option (ref str))))))
             (defn show (held) (hold held))
             (defn probe! (place next _) (set! place next) (prn (hold 1) (show place)))",
        );
        assert!(ties.lending_content_alone("show").is_empty());
    }

    #[test]
    fn a_generic_callee_that_returns_none_of_its_argument_lends_only_the_held_text() {
        let ties = TiesFixture::of(
            "(type text-of (fn ((ref (option (ref str)))) (ref str)))
             (defn text-of (held) (match held ((some text) text) (none \"none\")))
             (defn beside (item count) (prn item) count)
             (defn probe! (place (next (option (ref str))) _)
               (set! place next)
               (prn (beside 1 1) (beside true 1))
               (pair (beside (ref place) 1) (text-of place)))",
        );
        assert_eq!(ties.lending_content_alone("probe!"), ["place"]);
    }

    #[test]
    fn a_generic_callee_that_clones_its_argument_lends_only_the_held_text() {
        let ties = TiesFixture::of(
            "(type copy-of (where ((a clone)) (fn ((ref a)) a)))
             (defn copy-of (item) (clone item))
             (defn probe! (place (next (option (ref str))) _)
               (set! place next)
               (prn (copy-of 1))
               (copy-of place))",
        );
        assert_eq!(ties.lending_content_alone("probe!"), ["place"]);
    }
}
