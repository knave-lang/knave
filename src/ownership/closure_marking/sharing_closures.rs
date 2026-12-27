mod capture_taking;
mod holder_result_ties;
mod late_drops;

use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::ownership::every_borrow_kept::EveryBorrowKept;
use crate::ownership::lambda_address::LambdaAddress;
use crate::ownership::loans::{
    BodyFacts, BodyWalk, LoanRules, LoansBesideClosures, SharedCaptures,
};
use crate::types::{TypedLambda, TypedProgram};
use capture_taking::CaptureTaking;
use holder_result_ties::HolderResultTies;
use late_drops::LateDrops;

pub struct SharingClosures {
    sharing: FxHashSet<LambdaAddress>,
}

struct SharingSearch<'p> {
    rules: LoanRules<'p>,
    taking: CaptureTaking<'p>,
    late_drops: LateDrops<'p>,
}

impl SharingClosures {
    pub fn within(
        functions: &[&TypedLambda],
        program: &TypedProgram,
        destroyed: &FxHashSet<BindingId>,
    ) -> Self {
        let search = SharingSearch {
            rules: LoanRules::new(program, HolderResultTies::new(program), EveryBorrowKept),
            taking: CaptureTaking::new(program, destroyed),
            late_drops: LateDrops::new(program, destroyed),
        };
        Self {
            sharing: (functions.iter())
                .flat_map(|function| search.within(function))
                .collect(),
        }
    }

    pub fn include(&self, closure: &TypedLambda) -> bool {
        self.sharing.contains(&LambdaAddress::of(closure))
    }
}

impl SharingSearch<'_> {
    fn within(&self, lambda: &TypedLambda) -> Vec<LambdaAddress> {
        let facts = BodyWalk::new(&self.rules).walk(lambda);
        let mut sharing = self.sharing_in(&facts, lambda);
        for closure in facts.closures() {
            sharing.extend(self.within(closure.lambda()));
        }
        sharing
    }

    fn sharing_in(&self, facts: &BodyFacts<'_>, lambda: &TypedLambda) -> Vec<LambdaAddress> {
        let shared = SharedCaptures::new(
            LoansBesideClosures::from(facts),
            self.late_drops.in_body(lambda),
        );
        (facts.closures().iter())
            .filter(|closure| shared.are_taken_by(closure, &self.taking.of(closure.lambda())))
            .map(|closure| LambdaAddress::of(closure.lambda()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::ownership::OwnershipChecker;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::types::{InstantiationReport, TypedExpr, TypedExprKind};

    struct SharingFixture;

    impl SharingFixture {
        const DECLARATIONS: &str = r#"
            (deftype (thunk result) (rust "impl Fn() -> {0}"))
            (def delay (rust "{0}" (where (a) (fn ((fn () a)) (thunk a)))))
            (def count-up (rust "{0}" (where (a) (fn ((fn-mut () a)) (thunk a)))))
            (def force (rust "{0}()" (where (a) (fn ((thunk a)) a))))
            (def peek (rust "{0}()" (where (a) (fn ((ref (thunk a))) a))))
            (def beside (rust "{1}" (where (a) (fn ((ref str) (fn () a)) (thunk a)))))
            (defstruct car :make string :year int)
            (defstruct sign :make string :year int)
            (impl destructor sign (drop (self) (println "drop sign")))
            (defstruct tag :view (ref str))
            (impl destructor tag (drop (self) (println "drop tag")))
            (defn measuring (name) (delay (fn () (len name))))
            (defn measured (name) (fn () (len name)))"#;

        fn moves(parameters: &str, body: &str) -> Vec<bool> {
            let declarations = Self::DECLARATIONS;
            let mut source = LambdaSource::new(&format!(
                "{declarations}\n(defn make ({parameters}) {body})\n(defn main () (println 1))"
            ));
            OwnershipChecker::waived(source.program_mut(), &InstantiationReport::default());
            let mut moves = Vec::new();
            for expr in source.function("make").body.expressions() {
                Self::collect_moves(expr, &mut moves);
            }
            moves
        }

        fn collect_moves(expr: &TypedExpr, moves: &mut Vec<bool>) {
            if let TypedExprKind::Fn(closure) = &expr.kind {
                moves.push(closure.facts.is_move());
            }
            for child in expr.children() {
                Self::collect_moves(child, moves);
            }
        }
    }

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
    fn a_borrow_used_only_before_the_closure_leaves_it_a_move() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) view (as-str name)) (println view) (delay (fn () (len name))))"
            ),
            [true]
        );
    }

    #[test]
    fn a_borrow_used_after_the_closure_keeps_it_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) view (as-str name) size (delay (fn () (len name)))) (println view) size)"
            ),
            [false]
        );
    }

    #[test]
    fn a_borrow_that_the_closure_captures_keeps_it_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) view (as-str name)) (delay (fn () (+ (len name) (len view)))))"
            ),
            [false]
        );
    }

    #[test]
    fn a_borrow_that_a_later_closure_captures_keeps_the_first_one_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) view (as-str name) size (delay (fn () (len name))) show (fn () (println view))) (show) size)"
            ),
            [false, false]
        );
    }

    #[test]
    fn a_borrow_passed_beside_the_closure_keeps_it_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word)) (beside (as-str name) (fn () (len name))))"
            ),
            [false]
        );
    }

    #[test]
    fn a_borrow_returned_beside_the_closure_keeps_it_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) view (as-str name)) (pair view (delay (fn () (len name)))))"
            ),
            [false]
        );
    }

    #[test]
    fn a_borrow_of_another_field_leaves_the_closure_a_move() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (c (->car :make (str word) :year 1) year (ref (:year c)) size (delay (fn () (len (:make c))))) (println year) size)"
            ),
            [true]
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
    fn a_consumed_opaque_value_keeps_no_borrow() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) kept (measuring name) early (force kept) size (delay (fn () (len name)))) (println early) size)"
            ),
            [true]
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
    fn a_borrow_that_nothing_uses_after_the_closure_leaves_it_a_move() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) view (as-str name) size (delay (fn () (len name)))) size)"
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
}
