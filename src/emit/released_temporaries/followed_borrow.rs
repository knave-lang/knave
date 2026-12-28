use std::ops::Range;

use super::borrow_step::BorrowStep;
use super::inner_binding::InnerBinding;
use super::own_statement::OwnStatement;
use super::stored_borrow::StoredBorrow;
use crate::emit::followed_borrows::{BorrowReach, ReachedPlaces};
use crate::emit::held_locals::{HeldBorrow, HeldLocals};
use crate::emit::kept_stores::KeptStores;
use crate::emit::owner_rules::OwnerRules;
use crate::ownership::CarriedType;
use crate::types::TypedExpr;

mod held_parts;

pub use held_parts::HeldParts;

pub struct FollowedBorrow<'r, 'p> {
    rules: &'r OwnerRules<'p>,
    carried: Option<CarriedType>,
    held: HeldLocals,
    stores: KeptStores,
    needs_owner: bool,
    end: Option<usize>,
}

impl<'r, 'p> FollowedBorrow<'r, 'p> {
    pub fn along(rules: &'r OwnerRules<'p>, path: &[&TypedExpr]) -> Self {
        Self::along_a_value_owned_from(0, rules, path)
    }

    pub fn along_a_value_owned_from(
        owner: usize,
        rules: &'r OwnerRules<'p>,
        path: &[&TypedExpr],
    ) -> Self {
        Self::carrying(CarriedType::Free, rules).followed_from(owner, path)
    }

    fn carrying(carried: CarriedType, rules: &'r OwnerRules<'p>) -> Self {
        Self {
            rules,
            carried: Some(carried),
            held: HeldLocals::default(),
            stores: KeptStores::default(),
            needs_owner: false,
            end: None,
        }
    }

    fn followed_from(mut self, owner: usize, path: &[&TypedExpr]) -> Self {
        for start in (0..path.len() - 1).rev() {
            self.leave(path, start);
            if self.is_spent() {
                self.end_at(path, owner..start);
                break;
            }
        }
        self
    }

    fn end_at(&mut self, path: &[&TypedExpr], outer_forms: Range<usize>) {
        let start = outer_forms.end;
        let ends_in_an_inner_statement = || {
            (path.get(outer_forms.start..start + 2))
                .is_some_and(|forms| OwnStatement::new(self.rules).holds_one_of(forms))
        };
        if self.needs_owner && ends_in_an_inner_statement() {
            self.needs_owner = false;
        }
        self.end = Some(start);
    }

    fn leave(&mut self, path: &[&TypedExpr], start: usize) {
        let step = &path[start..];
        if let Some(carried) = &self.carried {
            let borrow = self.holding(carried.clone());
            let stored = StoredBorrow::new(self.rules).kept_along(path, start, borrow);
            self.stores.absorb(stored);
        }
        match InnerBinding::of(self.rules, step[0], step[1]) {
            Some(binding) => {
                self.leave_the_body(binding.body(), |carried| binding.places_of(carried));
            }
            None => self.leave_the_form(&path[..start + 2]),
        }
    }

    fn leave_the_form(&mut self, path_to_the_item: &[&TypedExpr]) {
        let Some(carried) = self.carried.take() else {
            return;
        };
        match BorrowStep::along(self.rules, path_to_the_item, self.holding(carried)) {
            BorrowStep::InPlace(places) => self.reach(places),
            BorrowStep::Escapes(places) => {
                self.needs_owner = true;
                self.reach(places);
            }
        }
    }

    fn holding(&self, carried: CarriedType) -> HeldBorrow<'_> {
        HeldBorrow {
            carried,
            held: &self.held,
        }
    }

    pub fn leave_the_body(
        &mut self,
        body: &BorrowReach<'_, 'p>,
        places_of: impl FnOnce(CarriedType) -> ReachedPlaces,
    ) {
        let places = self.carried.take().map(places_of).unwrap_or_default();
        self.stores.drop_locals(|local| body.is_private(local));
        self.reach(places);
        self.needs_owner = self.carried.is_some();
    }

    fn reach(&mut self, places: ReachedPlaces) {
        self.carried = Some(places.value).filter(|value| !value.is_free());
        self.stores.absorb(places.stores);
        self.held.extend(places.held);
    }

    pub fn has_ended(&self) -> bool {
        self.is_in_place() && self.carried.is_none()
    }

    fn is_spent(&self) -> bool {
        self.carried.is_none() && self.stores.are_empty()
    }

    pub fn end(&self) -> Option<usize> {
        self.end
    }

    pub fn is_in_place(&self) -> bool {
        !self.needs_owner && self.stores.are_empty()
    }

    pub fn into_carried(self) -> CarriedType {
        self.carried.unwrap_or(CarriedType::Free)
    }
}

#[cfg(test)]
mod tests {
    use super::FollowedBorrow;
    use crate::emit::owner_rules::OwnerRules;
    use crate::emit::test_program::TestProgram;

    struct FollowFixture;

    #[derive(Debug, PartialEq, Eq)]
    enum Place {
        Ended,
        Kept,
        Lifted,
    }

    impl FollowFixture {
        const TEMPORARY: &str = "(make-file)";
        const DECLARATIONS: &str = "
            (deftype file (rust \"std::fs::File\"))
            (def make-file (rust \"std::fs::File::open(\\\"a\\\").unwrap()\" (fn () file)))
            (type peek (fn ((ref file)) (ref file)))
            (defn peek (f) f)
            (type size (fn ((ref file)) int))
            (defn size (f) 1)
            (deftrait shown
              (name-of (fn ((ref self) (ref file)) (ref str))))
            (defstruct page :name string)
            (impl shown page (name-of (p f) (println (size f)) (as-str (:name p))))
            (type apply-it (where (a b) (fn (a (fn (a) b)) b)))
            (defn apply-it (v f) (f v))
            (type write-into (where (a b) (fn (a (vec a) (fn ((mut (vec a)) a) b)) b)))
            (defn write-into (v into f) (f (mut into) v))
            (type gather (where (a b) (fn (a (vec b) (fn ((mut (vec b)) a) unit)) (vec b))))
            (defn gather (v into f) (f (mut into) v) into)
            (type put-in (where ('a) (fn ((mut (vec (ref 'a file))) (ref 'a file)) unit)))
            (defn put-in (into h) (push! into h))
            (type name-in (fn ((ref file)) (ref str)))
            (defn name-in (f) (println (size f)) \"k\")
            (type tell (where (a) (fn (a (fn (a) unit)) unit)))
            (defn tell (v f) (f v))
            (type size-in (where ('a 'b) (fn ((ref 'a file) (ref 'b str)) (ref 'b str))))
            (defn size-in (f text) text)
            (type file-in (where ('a 'b) (fn ((ref 'a file) (ref 'b str)) (ref 'a file))))
            (defn file-in (f text) f)
            (def hold (rust \"{{ let kept = {0}; move |into: &mut Vec<_>| into.push(kept) }}\"
              (where ('a) (fn ((ref 'a file)) (fn ((mut (vec (ref 'a file)))) unit)))))
            (def bound (rust \"{{ let kept = {0}; kept }}\" (where (t) (fn ((ref t)) (ref t)))))";

        fn follow(value: &str) -> Place {
            let program = TestProgram::checked(
                format!(
                    "{}
                     (defn build (flag n page other)
                       (local kept (vec))
                       (local store (fn ((h (ref file))) (push! kept h) 1))
                       (local x {value})
                       (push! kept (peek (ref other)))
                       (println (size other) (len kept) (name-of (ref page) (ref other)))
                       1)
                     (defn main ()
                       (println (build true 1 (->page :name (str \"p\")) (make-file))))",
                    Self::DECLARATIONS
                )
                .leak(),
            );
            let bound = program.last_let_value("build");
            let plan = program.plan();
            let rules = OwnerRules::new(program.program(), &plan, program.definition("build"));
            let borrow = FollowedBorrow::along(&rules, &program.path_to(bound, Self::TEMPORARY));
            if borrow.has_ended() {
                Place::Ended
            } else if borrow.is_in_place() {
                Place::Kept
            } else {
                Place::Lifted
            }
        }

        fn assert_each(values: &[&str], expected: Place) {
            for value in values {
                assert_eq!(Self::follow(value), expected, "{value}");
            }
        }
    }

    #[test]
    fn a_borrow_goes_on_from_a_callee_that_stores_it_in_an_argument() {
        FollowFixture::assert_each(
            &[
                "((hold (peek (make-file))) (mut kept))",
                "(((fn (g) (fn ((into (mut (vec (ref file))))) (push! into g) 1))
                   (peek (make-file)))
                  (mut kept))",
            ],
            Place::Lifted,
        );
    }

    #[test]
    fn a_borrow_that_stays_within_a_block_ends_there() {
        FollowFixture::assert_each(
            &[
                "(do (local g (peek (make-file))) (size g))",
                "(do (local g (if flag (peek (make-file)) (peek (ref other)))) (size g))",
                "(do (local g (match n (1 (peek (make-file))) (_ (peek (ref other))))) (size g))",
                "(do (local g (loop (h (peek (make-file)) i 0) (if (< i 2) (recur h (+ i 1)) h))) (size g))",
                "(do (local g (do (local h (peek (make-file))) h)) (size g))",
                "(do (local g (bound (peek (make-file)))) (size g))",
                "(do (local v (vec)) (local g (peek (make-file))) (push! v g) (len v))",
                "((fn (h) (size h)) (peek (make-file)))",
                "(let-match ((pair h _) (pair (peek (make-file)) 1)) (size h))",
                "(match (pair (peek (make-file)) 1) ((pair h _) (size h)))",
            ],
            Place::Ended,
        );
    }

    #[test]
    fn a_borrow_that_a_call_passes_on_is_in_place() {
        FollowFixture::assert_each(
            &["(peek (make-file))", "(pair (peek (make-file)) 1)"],
            Place::Kept,
        );
    }

    #[test]
    fn a_borrow_that_leaves_an_inner_form_needs_an_owner() {
        FollowFixture::assert_each(
            &[
                "(if flag (peek (make-file)) (peek (ref other)))",
                "(do (local g (peek (make-file))) g)",
                "(do (local g (if flag (peek (make-file)) (peek (ref other)))) (some g))",
                "(do (local g (peek (make-file))) (push! kept g) 1)",
                "(let-match ((pair h _) (pair (peek (make-file)) 1)) h)",
                "(match (pair (peek (make-file)) 1) ((pair h _) h))",
                "(do (local v (vec)) (local g (apply-it 1 (fn (n) (println n) (pop! v)))) (push! v (peek (make-file))) g)",
                "(let-match ((pair v _) (pair (vec) 1)) (local g (peek (make-file))) (push! v g) v)",
                "(bound (peek (make-file)))",
                "(store (peek (make-file)))",
            ],
            Place::Lifted,
        );
    }

    #[test]
    fn a_borrow_ends_in_a_function_that_leaves_it_out() {
        FollowFixture::assert_each(
            &[
                "((rust \"last({0}, {1})\" (where ('a 'b) (fn ((ref 'a file) (ref 'b str)) (ref 'b str)))) (peek (make-file)) \"s\")",
                "((if flag size-in size-in) (peek (make-file)) \"s\")",
                "((loop (i 0) (if (< i 2) (recur (+ i 1)) size-in)) (peek (make-file)) \"s\")",
                "((if flag (fn ((h (ref file))) \"s\") (fn ((h (ref file))) \"t\")) (peek (make-file)))",
                "(apply-it (peek (make-file)) (fn (h) \"s\"))",
                "(apply-it (peek (make-file)) (fn (h) (apply-it h (fn (k) \"s\"))))",
                "(apply-it (peek (make-file)) (fn (h) (local seen (vec)) (push! seen h) \"s\"))",
                "(second (apply-it (peek (make-file)) (fn (h) (pair h \"s\"))))",
                "(write-into (peek (make-file)) (vec) (fn (into h) (push! into h) \"s\"))",
                "(write-into (peek (make-file)) (vec) (fn (into h) (apply-it 1 (fn (n) (push! into h) \"s\"))))",
                "(unwrap (get (hash-map \"k\" \"s\") (name-in (peek (make-file)))))",
                "(apply-it (peek (make-file)) (fn (h) (println (ok? (then-ok (ok-or (some 1) h) (fn (n) (ok (+ n (try (ok-or (some 2) h)))))))) \"s\"))",
                "(tell (peek (make-file)) (fn (h) (println (size h))))",
                "(second (unwrap (get (vec (pair (peek (make-file)) \"s\")) 0)))",
                "(unwrap (get (hash-map 7 \"s\") (ref (size (peek (make-file))))))",
                "(unwrap (then-some (some (peek (make-file))) (fn (h) (let (k (try (some h))) (size k)) (some \"s\"))))",
                "(unwrap-ok (then-ok (ok-or (some (peek (make-file))) 1) (fn (h) (size (try (the (result (ref file) int) (ok h)))) (the (result (ref str) int) (ok \"s\")))))",
            ],
            Place::Ended,
        );
    }

    #[test]
    fn a_borrow_goes_on_from_a_function_that_may_keep_it() {
        FollowFixture::assert_each(
            &[
                "((if flag file-in file-in) (peek (make-file)) \"s\")",
                "(gather (peek (make-file)) (the (vec (ref file)) (vec)) put-in)",
                "(gather (peek (make-file)) (the (vec (ref file)) (vec)) (fn (into h) (push! into h)))",
                "(apply-it (peek (make-file)) (fn (h) h))",
                "(apply-it (peek (make-file)) (fn (h) (apply-it h (fn (k) k))))",
                "(first (apply-it (peek (make-file)) (fn (h) (pair h \"s\"))))",
                "(write-into (peek (make-file)) (vec) (fn (into h) (push! into h) (unwrap (pop! into))))",
                "(first (unwrap (get (vec (pair (peek (make-file)) \"s\")) 0)))",
                "(unwrap (then-some (some (peek (make-file))) (fn (h) (let (k (try (some h))) (some k)))))",
                "(then-ok (ok-or (some (peek (make-file))) (ref other)) (fn (h) (let (k (try (ok-or (some 1) h))) (ok k))))",
                "(then-ok (ok-or (some 1) (peek (make-file))) (fn (n) (ok n)))",
            ],
            Place::Kept,
        );
    }

    #[test]
    fn a_borrow_that_a_closure_argument_stores_is_lifted() {
        FollowFixture::assert_each(
            &[
                "(apply-it (peek (make-file)) (fn (h) (push! kept h) \"s\"))",
                "(tell (peek (make-file)) (fn (h) (push! kept h)))",
                "(apply-it (peek (make-file)) store)",
                "(do (local g (peek (make-file))) ((if flag (fn ((a (ref file)) (b (ref file))) (println (size a)) b) (fn ((a (ref file)) (b (ref file))) (println (size a)) b)) g g))",
                "((unwrap (some size)) (peek (make-file)))",
                "(write-into (peek (make-file)) (vec) (fn (into h) (push! into h) (push! kept h) \"s\"))",
            ],
            Place::Lifted,
        );
    }

    #[test]
    fn a_trait_method_passes_on_only_what_its_signature_lends() {
        FollowFixture::assert_each(&["(name-of (ref page) (peek (make-file)))"], Place::Ended);
    }
}
