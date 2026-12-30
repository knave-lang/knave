use rustc_hash::FxHashMap;

use super::let_entry_search::LetEntrySearch;
use super::shared_let::SharedLet;
use crate::core::BindingId;
use crate::emit::held_closures::HeldClosures;
use crate::emit::let_annotation::LetAnnotation;
use crate::emit::plan::EmitPlan;
use crate::emit::unnamed_type::UnnamedType;
use crate::types::{TypedBinder, TypedExpr, TypedProgram};

#[derive(Default)]
pub(in crate::emit) struct SharedLets {
    lets: FxHashMap<BindingId, SharedLet>,
}

impl SharedLets {
    pub(in crate::emit) fn of(
        program: &TypedProgram,
        plan: &EmitPlan<'_>,
        definition: &TypedExpr,
    ) -> Self {
        Self {
            lets: LetEntrySearch::new(program, plan).shared_lets(definition),
        }
    }

    pub(in crate::emit) fn annotated(
        &self,
        binder: TypedBinder,
        annotation: &LetAnnotation<'_>,
    ) -> TypedBinder {
        let Some(shared) = self.lets.get(&binder.binding) else {
            return binder;
        };
        let unshared = if annotation.is_emitted(&binder) {
            binder.ty.clone()
        } else {
            UnnamedType::in_place_of_functions(&binder.ty)
        };
        TypedBinder {
            annotated: true,
            ty: shared.annotation_over(&unshared),
            ..binder
        }
    }

    pub(in crate::emit) fn settled(&self, local: BindingId, held: HeldClosures) -> HeldClosures {
        match self.lets.get(&local) {
            Some(shared) => shared.settled(held),
            None => held,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SharedLets;
    use crate::emit::test_program::TestProgram;

    struct SharedLetFixture;

    impl SharedLetFixture {
        const DECLARATIONS: &str = "
            (defstruct badge :label string :size int)
            (defenum (row a) (two a a) (one a) empty)
            (defenum (chain a) (link a (chain a)) end)
            (defn seven () 7)
            (defn eight () 8)
            (defn nine () 9)
            (defstruct (shelf a) :item a :size int)
            (defn big? (badge) (> (:size badge) 3))
            (defn small? (badge) (< (:size badge) 3))
            (defn run-it ((action (fn () int))) (action))
            (defn width ((text (ref str))) (len text))
            (defn height ((text (ref str))) (+ 1 (len text)))
            (defn add! ((actions (mut (vec (fn () int))))) (push! actions eight))
            (def chosen (if true seven eight))
            (def three (the (fn () int) (fn () 3)))
        ";

        fn shared_let_count(body: &str) -> usize {
            let source = format!("{} (defn main () {body})", Self::DECLARATIONS);
            let program = TestProgram::checked(source.leak());
            let definition = program.definition_value("main");
            let plan = program.plan();
            SharedLets::of(program.program(), &plan, definition)
                .lets
                .len()
        }
    }

    #[test]
    fn a_second_function_shares_the_let_that_it_reaches() {
        for body in [
            "(let (h seven) (set! h eight) (println (h)))",
            "(let (h (vec)) (push! h seven) (push! h eight) (println (len h)))",
            "(let (h (vec seven)) (set! (at h 0) eight) (println (len h)))",
            "(let (h (hash-map)) (set! h (assoc h 1 seven 2 eight)) (println (len h)))",
            "(let (h (vec seven) k (assoc h 0 eight)) (println (len k)))",
            "(let (h (vec seven) k (assoc h 0 seven)) (println (len (assoc k 0 eight))))",
            "(let (h none) (set! h (some seven)) (set! h (some eight)) (println (some? h)))",
            "(let (h (pair 1 seven)) (set! h (pair 2 eight)) (println (first h)))",
            "(let (h (row/two seven seven)) (set! h (row/one eight)) (println (match h ((row/one f) (f)) (_ 0))))",
            "(let (h chain/end) (set! h (chain/link seven (chain/link eight chain/end))) (println (match h ((chain/link f _) (f)) (chain/end 0))))",
            "(let (h (vec)) (push! h (fn () 1)) (push! h (fn () 1)) (println (len h)))",
            "(let (h (vec)) (push! h (vec seven)) (push! h (vec eight nine)) (println (len h)))",
            "(let (h (vec seven)) (push! h eight) (println (some? (pop! h))))",
        ] {
            assert_eq!(SharedLetFixture::shared_let_count(body), 1, "{body}");
        }
    }

    #[test]
    fn one_function_shares_no_let() {
        for body in [
            "(let (h seven) (set! h seven) (println (h)))",
            "(let (h (vec seven)) (push! h seven) (println (len h)))",
            "(let (h (pair seven eight)) (set! h (pair seven eight)) (println 1))",
            "(let (h (pair (some seven) (some eight))) (set! h (pair (some seven) (some eight))) (println 1))",
            "(let (h (row/two seven eight)) (set! h row/empty) (println (match h ((row/one f) (f)) (_ 0))))",
            "(let (h (vec seven)) (println (len h)))",
            "(let (h 1) (set! h 2) (println h))",
        ] {
            assert_eq!(SharedLetFixture::shared_let_count(body), 0, "{body}");
        }
    }

    #[test]
    fn a_place_that_a_function_pointer_enters_first_is_not_shared() {
        for body in [
            "(let (h (vec seven eight)) (push! h nine) (println (len h)))",
            "(let (h (vec)) (push! h (vec seven eight)) (push! h (vec nine)) (println (len h)))",
            "(let (h (reduce (range 0 2) (pair none (some seven)) (fn (held turn) (pair none none)))) (set! h (pair (some seven) none)) (println (some? (first h))))",
        ] {
            assert_eq!(SharedLetFixture::shared_let_count(body), 0, "{body}");
        }
    }

    #[test]
    fn a_function_that_is_not_written_directly_leaves_the_let_alone() {
        for body in [
            "(let (h chosen) (set! h seven) (set! h eight) (println (h)))",
            "(let (h (vec three)) (push! h seven) (push! h eight) (println (len h)))",
            "(let (h (vec)) (push! h chosen) (push! h seven) (push! h eight) (println (len h)))",
            "(let (n 1 h (vec)) (push! h seven) (push! h (fn () n)) (println (len h)))",
            "(let (h (rust \"Vec::new()\" (vec (fn () int)))) (push! h seven) (push! h eight) (println (len h)))",
            "(let (h (vec)) (push! h (the (fn () int) seven)) (push! h eight) (println (len h)))",
            "(let (h (vec seven) g (vec eight)) (push! h eight) (set! h g) (println (len h)))",
            "(let (h (some big?)) (set! h (some small?)) (println ((unwrap h) (->badge (str \"x\") 5))))",
            "(let (h (vec)) (set! (:item (at h 0)) seven) (set! (:item (at h 0)) eight) (println (len (the (vec (shelf (fn () int))) h))))",
            "(let (h (vec)) (add! h) (push! h seven) (push! h nine) (println (len h)))",
            "(let (h (vec)) (push! h seven) (insert-at! h 0 eight) (push! h nine) (println (len h)))",
            "(let (h (vec)) (push! h seven) (push! h eight) (let (r (mut h)) (push! r nine)) (println (len h)))",
            "(let (h (hash-map 1 seven)) (set! h (assoc h 2 eight)) (println (len h)))",
            "(let ((h (vec (fn () int))) (vec)) (push! h seven) (push! h eight) (println (len h)))",
        ] {
            assert_eq!(SharedLetFixture::shared_let_count(body), 0, "{body}");
        }
    }

    #[test]
    fn a_function_type_that_the_let_cannot_write_stays_out() {
        for body in [
            "(let (h (pair seven (iter (vec 1)))) (set! h (pair eight (iter (vec 2)))) (println 1))",
            "(let (h (vec)) (push! h (fn ((b (ref badge))) (:size b))) (push! h (fn ((b (ref badge))) 1)) (println (len h)))",
            "(let (h width) (set! h height) (println (h \"a\")))",
            "(let (h (fn () (fn () 1))) (set! h (fn () (fn () 2))) (println ((h))))",
            "(let (h run-it) (set! h (fn ((f (fn () int))) (f))) (println (h seven)))",
        ] {
            assert_eq!(SharedLetFixture::shared_let_count(body), 0, "{body}");
        }
    }
}
