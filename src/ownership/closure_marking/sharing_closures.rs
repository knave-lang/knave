mod capture_taking;
mod every_binder;
mod hand_overs;
mod holder_result_ties;
mod live_results;
mod read_sources;
mod result_reads;
mod sharing_search_caution;
mod source_search;

use std::rc::Rc;

use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::ownership::closure_results::ClosureResults;
use crate::ownership::every_borrow_kept::EveryBorrowKept;
use crate::ownership::lambda_address::LambdaAddress;
use crate::ownership::loans::{
    BodyFacts, BodyWalk, BorrowHoldingTypes, KeptReads, LateDrops, LoanPremises, LoanRules,
    PossibleBorrows, SharedCaptures, StoredLoans, StoringLocals, TakingClosure, WholeValues,
};
use crate::ownership::moved_captures::MovedCaptures;
use crate::ownership::owned_bindings::OwnedBindings;
use crate::ownership::owned_closures::OwnedClosures;
use crate::ownership::result_ties::ResultTies;
use crate::ownership::undivided_values::UndividedValues;
use crate::types::owners::PlainDrop;
use crate::types::{CopyRules, DefinitionTable, TypedLambda, TypedProgram};
use capture_taking::CaptureTaking;
use every_binder::EveryBinder;
use hand_overs::HandOvers;
use holder_result_ties::HolderResultTies;
use live_results::LiveResults;
use sharing_search_caution::SharingSearchCaution;

#[derive(Default)]
pub struct SharingClosures {
    sharing: FxHashSet<LambdaAddress>,
    enclosed: FxHashSet<LambdaAddress>,
}

struct SharingSearch<'p> {
    program: &'p TypedProgram,
    captures: MovedCaptures<'p>,
    results: ClosureResults<'p>,
    rules: LoanRules<'p>,
    taking: CaptureTaking<'p>,
    plain_drop: PlainDrop<'p>,
}

struct LocalsOfFunction<'p> {
    storing: StoringLocals,
    drops: LateDrops<'p>,
    owned: OwnedBindings<'p>,
    hand_overs: HandOvers<'p>,
}

impl SharingClosures {
    pub fn within(
        functions: &[&TypedLambda],
        program: &TypedProgram,
        destroyed: &FxHashSet<BindingId>,
    ) -> Self {
        let caution = Rc::new(SharingSearchCaution::new(program));
        let ties = Rc::new(ResultTies::new(program));
        let premises = LoanPremises {
            values: Box::new(WholeValues::new(Rc::clone(&ties))),
            ties: Box::new(HolderResultTies::new(ties, Rc::clone(&caution))),
            kept: KeptReads::new(program, EveryBorrowKept),
            borrow_holding: BorrowHoldingTypes::cautioned(program, caution),
        };
        let copy = CopyRules::new(&program.declarations, &program.generics);
        let undivided = UndividedValues::new(program.declarations.types(), destroyed);
        let definitions = DefinitionTable::of(program);
        let search = SharingSearch {
            program,
            captures: MovedCaptures::of_returned(&copy, &undivided),
            results: ClosureResults::new(program, &definitions),
            rules: LoanRules::from(premises),
            taking: CaptureTaking::new(program, destroyed),
            plain_drop: PlainDrop::new(program),
        };
        let mut found = Self::default();
        for function in functions {
            search.within(function, &mut found);
        }
        found
    }

    pub fn include(&self, closure: &TypedLambda) -> bool {
        self.sharing.contains(&LambdaAddress::of(closure))
    }

    pub fn is_enclosed(&self, closure: LambdaAddress) -> bool {
        self.enclosed.contains(&closure)
    }
}

impl SharingSearch<'_> {
    fn within(&self, lambda: &TypedLambda, found: &mut SharingClosures) {
        let binders = EveryBinder::within(lambda);
        let locals = LocalsOfFunction {
            storing: StoringLocals::among(&binders, &self.rules),
            drops: LateDrops::among(&binders, &self.plain_drop),
            owned: OwnedClosures::bound_in(self.captures, self.results, &[lambda]),
            hand_overs: HandOvers::within(lambda, self.program),
        };
        let borrows = PossibleBorrows::new(&self.rules);
        self.beside(lambda, &locals, found);
        (found.sharing).extend(LiveResults::closures_beside(lambda, &self.taking, borrows));
    }

    fn beside(
        &self,
        lambda: &TypedLambda,
        locals: &LocalsOfFunction<'_>,
        found: &mut SharingClosures,
    ) {
        let facts = BodyWalk::new(&self.rules).walk(lambda);
        self.sort_closures_of(&facts, locals, found);
        for closure in facts.closures() {
            self.beside(closure.lambda(), locals, found);
        }
    }

    fn sort_closures_of(
        &self,
        facts: &BodyFacts<'_>,
        locals: &LocalsOfFunction<'_>,
        found: &mut SharingClosures,
    ) {
        let closures = self.taking_closures(facts, locals);
        let shared = SharedCaptures::new(
            &closures,
            StoredLoans::from(facts).held_after_flowing_into(&locals.storing),
            &locals.drops,
        );
        for taking in &closures {
            let closure = LambdaAddress::of(taking.closure.lambda());
            if shared.are_taken_by(taking) {
                found.sharing.insert(closure);
            } else if shared.are_taken_around(taking) {
                found.enclosed.insert(closure);
            }
        }
    }

    fn taking_closures<'w>(
        &self,
        facts: &BodyFacts<'w>,
        locals: &LocalsOfFunction<'_>,
    ) -> Vec<TakingClosure<'w>> {
        (facts.closures().iter())
            .map(|closure| {
                let owned = self.captures.when_made(closure.lambda(), &locals.owned);
                let owns_a_capture = !owned.is_empty();
                TakingClosure {
                    closure: *closure,
                    taken: self.taking.of(closure.lambda()),
                    owns_a_capture,
                    hand_overs: if owns_a_capture {
                        locals.hand_overs.of_an_owning(closure.lambda())
                    } else {
                        locals.hand_overs.of_a_borrowing(closure.lambda())
                    },
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::ownership::closure_marking::sharing_fixture::SharingFixture;

    #[test]
    fn a_closure_over_an_unlent_local_moves_it() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word)) (delay (fn () (len name))))"
            ),
            [true]
        );
    }

    #[test]
    fn a_borrow_used_only_before_the_closure_keeps_it_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) view (text-of name)) (println view) (delay (fn () (len name))))"
            ),
            [false]
        );
    }

    #[test]
    fn a_borrow_used_after_the_closure_keeps_it_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) view (text-of name) size (delay (fn () (len name)))) (println view) size)"
            ),
            [false]
        );
    }

    #[test]
    fn a_borrow_that_the_closure_captures_keeps_it_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) view (text-of name)) (delay (fn () (+ (len name) (len view)))))"
            ),
            [false]
        );
    }

    #[test]
    fn a_borrow_that_a_later_closure_captures_keeps_the_first_one_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) view (text-of name) size (delay (fn () (len name))) show (fn () (println view))) (show) size)"
            ),
            [false, false]
        );
    }

    #[test]
    fn a_borrow_passed_beside_the_closure_keeps_it_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word)) (beside (text-of name) (fn () (len name))))"
            ),
            [false]
        );
    }

    #[test]
    fn a_borrow_returned_beside_the_closure_keeps_it_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) view (text-of name)) (pair view (delay (fn () (len name)))))"
            ),
            [false]
        );
    }

    #[test]
    fn a_borrow_of_another_field_keeps_the_closure_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (c (->car :make (str word) :year 1) year (ref (:year c)) size (delay (fn () (len (:make c))))) (println year) size)"
            ),
            [false]
        );
    }

    #[test]
    fn a_borrow_of_another_field_of_a_destructor_type_keeps_the_closure_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (c (->sign :make (str word) :year 1) year (ref (:year c)) size (delay (fn () (len (:make c))))) (println year) size)"
            ),
            [false]
        );
    }

    #[test]
    fn a_borrow_of_a_copy_field_leaves_the_closure_a_move() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (c (->car :make (str word) :year 1) year (ref (:year c)) size (delay (fn () (:year c)))) (println year) size)"
            ),
            [true]
        );
    }

    #[test]
    fn a_borrow_through_a_ref_parameter_leaves_the_closure_a_move() {
        assert_eq!(
            SharingFixture::moves(
                "(c (ref car))",
                "(let (make (ref (:make c)) size (delay (fn () (len (:make c))))) (println make) size)"
            ),
            [true]
        );
    }

    #[test]
    fn a_borrow_of_another_field_behind_a_mut_parameter_keeps_the_closure_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(c (mut car))",
                "(let (year (ref (:year c)) size (delay (fn () (len (:make c))))) (println year) size)"
            ),
            [false]
        );
    }

    #[test]
    fn a_mut_parameter_read_after_the_closure_keeps_it_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(items (mut (vec int)))",
                "(let (size (delay (fn () (len items)))) (println (len items)) size)"
            ),
            [false]
        );
    }

    #[test]
    fn a_local_that_the_closure_changes_and_a_later_read_keep_it_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "",
                "(let (count 0 next (count-up (fn () (set! count (+ count 1)) count))) (println count) next)"
            ),
            [false]
        );
    }

    #[test]
    fn a_changed_local_that_nothing_reads_later_leaves_the_closure_a_move() {
        assert_eq!(
            SharingFixture::moves(
                "",
                "(let (count 0) (count-up (fn () (set! count (+ count 1)) count)))"
            ),
            [true]
        );
    }

    #[test]
    fn a_changed_local_that_an_earlier_closure_still_borrows_keeps_the_closure_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "",
                "(let (count 0 seen (delay (fn () count)) next (count-up (fn () (set! count (+ count 1)) count))) (println (peek seen)) next)"
            ),
            [false, false]
        );
    }

    #[test]
    fn an_opaque_value_used_later_keeps_the_borrow_of_its_closure() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) kept (delay (fn () (len name))) size (delay (fn () (len name)))) (println (peek kept)) size)"
            ),
            [false, false]
        );
    }

    #[test]
    fn an_opaque_value_still_in_scope_keeps_its_borrow() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) kept (measuring name) early (peek kept) size (delay (fn () (len name)))) (println early) size)"
            ),
            [false]
        );
    }

    #[test]
    fn an_opaque_value_that_a_function_took_keeps_the_closure_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) kept (measuring name) early (dispose kept) size (delay (fn () (len name)))) size)"
            ),
            [false]
        );
    }

    #[test]
    fn a_closure_made_again_in_a_loop_is_no_borrow_of_its_own_capture() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word)) (loop (i 0) (let (size (delay (fn () (len name)))) (if (< i 2) (recur (+ i 1)) size))))"
            ),
            [false, true]
        );
    }

    #[test]
    fn a_borrow_made_after_the_closure_leaves_it_a_move() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) size (delay (fn () (len name))) view (as-str name)) (println view) size)"
            ),
            [true]
        );
    }

    #[test]
    fn a_destructor_value_still_in_scope_keeps_its_borrow() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) kept (->tag :view (as-str name)) size (delay (fn () (len name)))) size)"
            ),
            [false]
        );
    }

    #[test]
    fn an_opaque_value_in_an_option_still_in_scope_keeps_its_borrow() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) kept (some (measuring name)) size (delay (fn () (len name)))) size)"
            ),
            [false]
        );
    }

    #[test]
    fn a_returned_closure_still_in_scope_keeps_its_borrow() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) kept (measured name) early (kept) size (delay (fn () (len name)))) (println early) size)"
            ),
            [false]
        );
    }

    #[test]
    fn a_borrow_made_and_returned_after_the_closure_leaves_it_a_move() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) size (delay (fn () (len name)))) (pair (as-str name) size))"
            ),
            [true]
        );
    }

    #[test]
    fn a_vector_that_the_closure_changes_and_a_later_read_keep_it_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "",
                "(let (items (vec 1) next (count-up (fn () (push! items 2) (len items)))) (println (len items)) next)"
            ),
            [false]
        );
    }

    #[test]
    fn a_vector_that_the_closure_changes_and_an_earlier_closure_borrows_keeps_it_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "",
                "(let (items (vec 1) seen (delay (fn () (len items))) next (count-up (fn () (push! items 2) (len items)))) (println (peek seen)) next)"
            ),
            [false, false]
        );
    }

    #[test]
    fn a_closure_that_the_function_returns_itself_moves_beside_a_later_borrow() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) other (str word) view (as-str name) plain (fn () (len name)) size (delay (fn () (len other)))) (println view) (pair plain size))"
            ),
            [true, true]
        );
    }

    #[test]
    fn two_closures_over_a_borrow_still_in_scope_keep_the_next_one_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) view (text-of name) part (fn () (len view)) whole (fn () (part))) (println (whole)) (delay (fn () (len name))))"
            ),
            [false, false, false]
        );
    }

    #[test]
    fn a_closure_over_a_borrow_still_in_scope_keeps_the_next_one_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) view (text-of name) part (fn () (len view))) (println (part)) (delay (fn () (len name))))"
            ),
            [false, false]
        );
    }

    #[test]
    fn a_copy_of_a_local_that_an_earlier_closure_still_changes_keeps_the_closure_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "",
                "(let (count 0 next (fn () (set! count (+ count 1)) count) seen (delay (fn () count))) (println (next)) seen)"
            ),
            [false, false]
        );
    }

    #[test]
    fn a_copy_of_a_local_that_an_earlier_closure_still_reads_leaves_the_closure_a_move() {
        assert_eq!(
            SharingFixture::moves(
                "(count int)",
                "(let (seen (fn () count) kept (delay (fn () count))) (println (seen)) kept)"
            ),
            [false, true]
        );
    }

    #[test]
    fn a_matched_closure_over_a_borrow_still_in_scope_keeps_the_next_one_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) view (text-of name)) (match (fn () (len view)) (part (do (println (part)) (delay (fn () (len name)))))))"
            ),
            [false, false]
        );
    }

    #[test]
    fn a_move_of_another_local_leaves_an_opaque_value_in_scope() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) other (str word) kept (measuring name) moved (vec other) size (delay (fn () (len name)))) (println (len moved)) size)"
            ),
            [false]
        );
    }
    #[test]
    fn a_borrow_of_a_field_returned_beside_the_closure_keeps_it_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(c (mut car))",
                "(->labeled :label (ref (:year c)) :value (delay (fn () (len (:make c)))))"
            ),
            [false]
        );
    }

    #[test]
    fn a_vector_of_opaque_values_read_later_keeps_each_closure_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "",
                "(let (kept (vec (delay (fn () 1))) size (delay (fn () (len kept)))) (println (len kept)) size)"
            ),
            [false, false]
        );
    }
}
