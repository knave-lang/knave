use super::borrow_reach::BorrowReach;
use super::bound_names::BoundNames;
use super::call_stores::CallStores;
use super::owner_rules::OwnerRules;
use super::path_step::PathStep;
use super::store_target::StoreTarget;
use crate::ownership::CarriedType;
use crate::types::TypedExpr;

#[derive(Clone, Copy)]
pub struct StoredBorrow<'r, 'p> {
    rules: &'r OwnerRules<'p>,
    names: BoundNames<'r, 'p>,
}

impl<'r, 'p> StoredBorrow<'r, 'p> {
    pub fn new(rules: &'r OwnerRules<'p>, names: BoundNames<'r, 'p>) -> Self {
        Self { rules, names }
    }

    pub fn outlasts_its_statement(
        self,
        path: &[&TypedExpr],
        start: usize,
        carried: &CarriedType,
    ) -> bool {
        let Some((call, position)) = PathStep::first_of(&path[start..]).passed_argument() else {
            return false;
        };
        let statement = path[Self::statement_start(path, start)];
        let targets = CallStores::new(self.rules).targets_of(call, position, carried.clone());
        (targets.into_iter())
            .filter(|target| target.is_kept_after(self.rules, statement))
            .any(|target| !self.stays_inside(target, &path[..=start]))
    }

    fn statement_start(path: &[&TypedExpr], start: usize) -> usize {
        let starts = |index: &usize| PathStep::first_of(&path[*index - 1..]).starts_a_statement();
        (1..=start).rev().find(starts).unwrap_or(0)
    }

    fn stays_inside(self, target: StoreTarget<'_>, path: &[&TypedExpr]) -> bool {
        let StoreTarget::Local(local, _) = target else {
            return false;
        };
        let mut blocks = path
            .windows(2)
            .filter_map(|step| PathStep::first_of(step).block());
        self.names.are_private_with(local)
            || blocks.any(|block| BorrowReach::of(self.rules, block).is_private(local))
    }
}

#[cfg(test)]
mod tests {
    use crate::emit::bound_names::BoundNames;
    use crate::emit::owner_rules::OwnerRules;
    use crate::emit::released_temporary::ReleasedTemporary;
    use crate::emit::test_program::TestProgram;

    struct StoreFixture;

    impl StoreFixture {
        const SOURCE: &str = "
            (deftype file (rust \"std::fs::File\"))
            (def make-file (rust \"std::fs::File::open(\\\"a\\\").unwrap()\" (fn () file)))
            (type peek (fn ((ref file)) (ref file)))
            (defn peek (f) f)
            (type free (fn ((ref file)) int))
            (defn free (f) 1)
            (defstruct opened :file (ref file))
            (defn put! (kept item) (push! kept item) item)
            (def fill! (rust \"{{ {0}.file = {1}; {1} }}\"
              (where ('a) (fn ((mut opened) (ref 'a file)) (ref 'a file)))))
            (deftype (sink item) (rust \"std::io::BufWriter<{0}>\"))
            (def sink-into (rust \"todo!()\" (where (a) (fn (a) (sink a)))))
            (def sink! (rust \"std::convert::identity(({0}, {1})).1\" (where (a) (fn ((mut (sink a)) a) a))))
            (defn stored-outside-and-never-read ()
              (local v (vec))
              (local x (do (local g (peek (make-file))) (println (free (put! v g))) 1))
              x)
            (defn stored () (local v (vec)) (local x (put! v (peek (make-file)))) (len v))
            (defn stored-in-a-field (f)
              (local o (->opened :file (peek f)))
              (local x (fill! o (peek (make-file))))
              (free (:file o)))
            (defn stored-below-a-pair ()
              (local v (vec)) (local x (pair (put! v (peek (make-file))) 1)) (len v))
            (defn stored-for-an-inner-body ()
              (local v (vec))
              (local x ((fn (f) (println (len v)) 1) (put! v (peek (make-file)))))
              x)
            (defn stored-in-a-value-that-drops (f)
              (local v (sink-into (peek f)))
              (local x (sink! v (peek (make-file))))
              1)
            (defn stored-in-a-returned-local ()
              (local x (do (local v (vec)) (local g (put! v (peek (make-file)))) v))
              (len x))
            (defn stored-in-an-inner-block ()
              (local x (pair (do
                (local v (vec)) (local g (put! v (peek (make-file)))) (println (len v)) \"s\") 1))
              1)
            (defn stored-and-read-in-the-block ()
              (local v (vec))
              (local x (do (local g (put! v (peek (make-file)))) (println (len v)) 1))
              x)
            (defn stored-for-nothing ()
              (local v (vec)) (println (len v)) (local x (put! v (peek (make-file)))) 1)
            (defn stored-and-read-at-once ()
              (local v (vec)) (local x (pair (put! v (peek (make-file))) (len v))) 1)
            (defn stored-in-a-temporary ()
              (local x (put! (vec) (peek (make-file)))) 1)
            (defn main ())";

        fn releases(function: &str, names: BoundNames<'static, 'static>) -> bool {
            let program: &TestProgram =
                Box::leak(Box::new(TestProgram::with_inferred_modes(Self::SOURCE)));
            let plan = Box::leak(Box::new(program.plan()));
            let rules = OwnerRules::new(program.program(), plan, program.definition(function));
            let path = program.path_to(program.last_let_value(function), "(make-file)");
            ReleasedTemporary::new(&rules, names).is_last_of(&path)
        }

        fn assert_released(function: &str) {
            assert!(
                Self::releases(function, BoundNames::AlwaysUsed),
                "{function}"
            );
        }

        fn assert_kept(function: &str) {
            assert!(!Self::releases(function, BoundNames::Unbound), "{function}");
        }
    }

    #[test]
    fn a_call_that_stores_the_borrow_in_a_name_used_later_keeps_the_temporary() {
        for function in [
            "stored",
            "stored-in-a-field",
            "stored-below-a-pair",
            "stored-for-an-inner-body",
            "stored-in-a-value-that-drops",
            "stored-and-read-in-the-block",
            "stored-in-a-returned-local",
        ] {
            StoreFixture::assert_kept(function);
        }
    }

    #[test]
    fn a_call_that_stores_the_borrow_in_a_name_of_an_inner_block_releases_the_temporary() {
        StoreFixture::assert_released("stored-in-an-inner-block");
    }

    #[test]
    fn a_call_that_stores_the_borrow_in_a_name_no_longer_used_releases_the_temporary() {
        for function in [
            "stored-for-nothing",
            "stored-and-read-at-once",
            "stored-in-a-temporary",
        ] {
            assert!(
                StoreFixture::releases(function, BoundNames::Unbound),
                "{function}"
            );
        }
    }

    #[test]
    fn a_block_that_stores_the_borrow_in_an_unread_name_releases_the_temporary() {
        StoreFixture::assert_released("stored-outside-and-never-read");
    }
}
