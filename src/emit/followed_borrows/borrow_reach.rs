use super::borrow_flows::BorrowFlows;
use super::carried_locals::CarriedLocals;
use super::closure_search::ClosureSearch;
use crate::core::BindingId;
use crate::emit::held_locals::{HeldLocals, HeldValue};
use crate::emit::kept_stores::KeptStores;
use crate::emit::local_regions::LocalRegions;
use crate::emit::owner_rules::OwnerRules;
use crate::ownership::CarriedType;
use crate::types::{TypedBinder, TypedBlock, TypedExpr, TypedLambda};

pub struct BorrowReach<'b, 'p> {
    rules: &'b OwnerRules<'p>,
    form: &'b TypedExpr,
    block: &'b TypedBlock,
    flows: BorrowFlows<'b>,
}

pub struct ReachedPlaces {
    pub value: CarriedType,
    pub stores: KeptStores,
    pub held: HeldLocals,
}

impl Default for ReachedPlaces {
    fn default() -> Self {
        Self::of_value(CarriedType::Free)
    }
}

impl ReachedPlaces {
    pub fn of_value(value: CarriedType) -> Self {
        Self {
            value,
            stores: KeptStores::default(),
            held: HeldLocals::default(),
        }
    }

    pub fn merged(mut self, other: Self) -> Self {
        self.stores.absorb(other.stores);
        self.held.extend(other.held);
        Self {
            value: self.value.merged(other.value),
            ..self
        }
    }

    pub fn stay_inside(&self) -> bool {
        self.value.is_free() && self.stores.are_empty()
    }
}

impl<'b, 'p> BorrowReach<'b, 'p> {
    pub fn of(rules: &'b OwnerRules<'p>, form: &'b TypedExpr, block: &'b TypedBlock) -> Self {
        Self {
            rules,
            form,
            block,
            flows: BorrowFlows::within(block),
        }
    }

    pub fn of_called(
        rules: &'b OwnerRules<'p>,
        form: &'b TypedExpr,
        lambda: &'b TypedLambda,
    ) -> Self {
        Self {
            rules,
            form,
            block: &lambda.body,
            flows: BorrowFlows::within_called(lambda),
        }
    }

    pub fn follow(&self, names: Vec<(&TypedBinder, CarriedType)>) -> ReachedPlaces {
        let regions = LocalRegions::new(self.rules);
        let starts = names
            .into_iter()
            .map(|(name, part)| (name.binding, regions.first_value(name.binding, part)));
        self.places_from(starts.collect())
    }

    fn places_from(&self, starts: HeldLocals) -> ReachedPlaces {
        let closures = ClosureSearch::new(self.rules);
        let locals = CarriedLocals::from(closures.functions(), &self.flows, starts);
        let tail = self.block.tail();
        ReachedPlaces {
            value: tail.map_or(CarriedType::Free, |tail| locals.of(tail)),
            stores: LocalRegions::new(self.rules).kept_after(locals.stores(), self.form),
            held: locals.into_held(),
        }
    }

    pub fn lends_to_the_value(&self, local: BindingId) -> bool {
        let lending = HeldLocals::lending(local);
        let closures = ClosureSearch::new(self.rules);
        let locals = CarriedLocals::from(closures.functions(), &self.flows, lending);
        (self.block.tail()).is_some_and(|tail| !locals.of(tail).is_free())
    }

    pub fn is_private(&self, local: BindingId) -> bool {
        self.flows.locals.contains(&local)
            && self
                .places_from(HeldLocals::from_iter([(local, HeldValue::anywhere())]))
                .stay_inside()
    }
}

#[cfg(test)]
mod tests {
    use super::BorrowReach;
    use crate::emit::owner_rules::OwnerRules;
    use crate::emit::test_program::TestProgram;
    use crate::types::{TypedBodyItem, TypedControl, TypedExprKind};

    struct ReachFixture {
        program: TestProgram,
    }

    impl ReachFixture {
        const DECLARATIONS: &str = "
            (deftype file (rust \"std::fs::File\"))
            (def make-file (rust \"std::fs::File::open(\\\"a\\\").unwrap()\" (fn () file)))
            (type peek (fn ((ref file)) (ref file)))
            (defn peek (f) f)
            (type size (fn ((ref file)) int))
            (defn size (f) 1)
            (type pick (where ('a 'b) (fn ((ref 'a file) (ref 'b str)) (ref 'b str))))
            (defn pick (f text) text)
            (defstruct opened :file (ref file) :count int)
            (defstruct (labeled 'a 'b) :file (ref 'a file) :name (ref 'b str))
            (defstruct (shown a b) :file a :name b)
            (defn listed (item) (vec item))
            (defenum (either a b) (one a) (both a b))
            (def fill! (rust \"{0}.file = {1}\"
              (where ('a) (fn ((mut opened) (ref 'a file)) unit))))
            (defn tap! (kept item) (push! kept item) item)
            (defn given (item) item)
            (def recount! (rust \"{0}.count = 2\" (fn ((mut opened)) unit)))";

        fn new(block: &str) -> Self {
            Self {
                program: TestProgram::checked(
                    format!(
                        "{}
                     (defn build (flag other)
                       (local x (do (local g (peek (make-file))) {block}))
                       (println (size other))
                       1)
                     (defn main () (println (build true (make-file))))",
                        Self::DECLARATIONS
                    )
                    .leak(),
                ),
            }
        }

        fn reaches(block: &str) -> bool {
            let fixture = Self::new(block);
            let program = &fixture.program;
            let value = program.last_let_value("build");
            let TypedExprKind::Control(TypedControl::Block(block)) = &value.kind else {
                panic!("the local's value is a block");
            };
            let TypedBodyItem::Let(binder, _) = &block.items[0] else {
                panic!("the block starts with a local");
            };
            let plan = program.plan();
            let rules = OwnerRules::new(program.program(), &plan, value);
            !BorrowReach::of(&rules, value, block).is_private(binder.binding)
        }

        fn assert_each(blocks: &[&str], expected: bool) {
            for block in blocks {
                assert_eq!(Self::reaches(block), expected, "{block}");
            }
        }
    }

    #[test]
    fn a_local_that_the_value_passes_on_reaches_it() {
        ReachFixture::assert_each(
            &[
                "g",
                "(local h g) h",
                "(if flag g (peek (ref other)))",
                "(local r (ref g)) (deref r)",
                "(->opened :file g :count 1)",
                "(match (some g) ((some h) h) (none (peek (ref other))))",
            ],
            true,
        );
    }

    #[test]
    fn a_local_that_a_call_passes_on_reaches_the_value() {
        ReachFixture::assert_each(
            &[
                "(peek g)",
                "((fn (h) h) g)",
                "((fn (n) g) 1)",
                "(loop (i 0) (if (< i 2) (recur (+ i 1)) g))",
                "(loop (h (peek (ref other)) i 0) (if (< i 2) (recur g (+ i 1)) h))",
                "(local f (fn () g)) (f)",
                "(local f (fn () (size g))) f",
            ],
            true,
        );
    }

    #[test]
    fn a_local_that_something_stores_reaches_the_value() {
        ReachFixture::assert_each(
            &[
                "(local v (vec)) (push! v g) v",
                "(local r (pair (peek (ref other)) 1)) (local h (pair g 2)) (set! r h) r",
                "(local v (vec)) (push! v g) (local w v) w",
                "(local v (vec)) (local f (fn () (push! v g))) (f) v",
                "(local v (vec))
                 (local f (fn ((into (mut (vec (ref file))))) (push! into g)))
                 (f (mut v))
                 v",
                "(local v (vec))
                 ((given (fn ((into (mut (vec (ref file))))) (push! into g))) (mut v))
                 v",
                "(local v (vec)) ((given (fn () (push! v g)))) v",
                "(local v (vec)) (local w (vec g)) (for-each (iter w) (fn (y) (push! v (deref y)))) v",
                "(local v (vec)) (if flag (push! v g) (do)) v",
                "(local v (vec)) (local f (fn (h) (push! v h))) (f g) v",
                "(local v (vec)) (local h (tap! v g)) (println (len v) (size h)) v",
                "(local o (->opened :file (peek (ref other)) :count 1)) (fill! o g) o",
                "(local v (vec))
                 (loop (h (peek (ref other)) i 0)
                   (push! v h)
                   (if (< i 2) (recur g (+ i 1)) (do)))
                 v",
            ],
            true,
        );
    }

    #[test]
    fn a_local_that_the_value_only_reads_does_not_reach_it() {
        ReachFixture::assert_each(
            &[
                "(size g)",
                "(println (size g)) \"s\"",
                "(if (< (size g) 2) \"s\" \"t\")",
                "(pick g \"s\")",
                "((given pick) g \"s\")",
                "(local f (fn ((into (mut (vec (ref file))))) (push! into g)))
                 (local u (vec))
                 (f (mut u))
                 \"s\"",
                "(((given (fn () (fn (h) (size h))))) g) \"s\"",
                "(:count (->opened :file g :count 1))",
                "(local w (vec g)) (println (len w)) \"s\"",
                "((fn (h) (println (size h))) g) \"s\"",
                "(match (size g) (1 \"s\") (_ \"t\"))",
                "(loop (i 0) (if (< i (size g)) (recur (+ i 1)) \"s\"))",
                "(local o (->opened :file g :count 1)) (recount! o) \"s\"",
                "(local v (vec)) (push! v g) (println (len v)) \"s\"",
                "(local v (vec)) (println (size (tap! v g)) (len v)) \"s\"",
                "(for-each (iter (vec 1 2)) (fn (y) (println y (size g)))) \"s\"",
                "(loop (h g i 0) (if (< i 2) (recur g (+ i 1)) \"s\"))",
                "(println (size g)) (local v (vec)) (local f (fn (h) (push! v h))) (f (peek (ref other))) \"s\"",
                "(local f (fn (h) (pair (size h) h))) (let-match ((pair n _) (f g)) n)",
            ],
            false,
        );
    }

    #[test]
    fn a_part_read_from_a_built_value_reaches_the_value_only_if_the_part_holds_the_local() {
        for (held, other) in [
            ("(first (pair g \"s\"))", "(second (pair g \"s\"))"),
            (
                "(:file (->labeled :file g :name \"s\"))",
                "(:name (->labeled :file g :name \"s\"))",
            ),
            (
                "(:file (->shown :file g :name \"s\"))",
                "(:name (->shown :file g :name \"s\"))",
            ),
            (
                "(first (second (pair 1 (pair g \"s\"))))",
                "(second (second (pair 1 (pair g \"s\"))))",
            ),
            (
                "(first (at (listed (pair g \"s\")) 0))",
                "(second (at (listed (pair g \"s\")) 0))",
            ),
            (
                "(local p (pair g \"s\")) (first p)",
                "(local p (pair g \"s\")) (second p)",
            ),
            (
                "(let-match ((pair h _) (pair g \"s\")) h)",
                "(let-match ((pair _ k) (pair g \"s\")) k)",
            ),
            (
                "(match (some (pair g \"s\")) ((some p) (first p)) (none (peek (ref other))))",
                "(match (some (pair g \"s\")) ((some p) (second p)) (none \"z\"))",
            ),
            (
                "(match (either/both g \"s\") ((either/one h) h) ((either/both h _) h))",
                "(match (either/both g \"s\") ((either/one _) \"z\") ((either/both _ k) k))",
            ),
        ] {
            ReachFixture::assert_each(&[held], true);
            ReachFixture::assert_each(&[other], false);
        }
    }

    #[test]
    fn a_closure_reaches_the_value_only_if_it_captures_the_local() {
        ReachFixture::assert_each(&["(local n (size g)) (fn (i) (+ i n))"], false);
    }
}
