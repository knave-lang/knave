use super::borrow_step::BorrowStep;
use super::bound_names::BoundNames;
use super::called_templates::CalledTemplates;
use super::extended_owner::ExtendedOwner;
use super::owner_rules::OwnerRules;
use super::stored_borrow::StoredBorrow;
use crate::ownership::{CarriedType, PromotedConstants};
use crate::types::{BorrowedIndex, TypedExpr, TypedExprKind};

#[derive(Clone, Copy)]
pub struct ReleasedTemporary<'r, 'p> {
    rules: &'r OwnerRules<'p>,
    names: BoundNames<'r, 'p>,
    spared: SparedTemporaries,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SparedTemporaries {
    Plain,
    None,
}

impl<'r, 'p> ReleasedTemporary<'r, 'p> {
    pub fn new(rules: &'r OwnerRules<'p>, names: BoundNames<'r, 'p>) -> Self {
        Self {
            rules,
            names,
            spared: SparedTemporaries::Plain,
        }
    }

    pub fn of_an_escaping_borrow(self) -> Self {
        Self {
            spared: SparedTemporaries::None,
            ..self
        }
    }

    pub fn is_last_of(self, path: &[&TypedExpr]) -> bool {
        let Some(temporary) = path.last() else {
            return false;
        };
        if self.leaves_lasting_values_in_place() && self.outlasts_its_borrow(temporary, path) {
            return true;
        }
        let is_spared =
            self.spared == SparedTemporaries::Plain && !self.may_drop_with_effect(temporary);
        !is_spared && self.borrow_ends_along(path)
    }

    fn leaves_lasting_values_in_place(self) -> bool {
        self.spared == SparedTemporaries::None || self.names.leave_lasting_values_in_place()
    }

    fn outlasts_its_borrow(self, temporary: &TypedExpr, path: &[&TypedExpr]) -> bool {
        self.is_constant(temporary)
            || self.is_an_item_lent_in_place(temporary, path)
            || ExtendedOwner::new(self.rules).ends(path)
    }

    fn is_an_item_lent_in_place(self, temporary: &TypedExpr, path: &[&TypedExpr]) -> bool {
        let TypedExprKind::Call(callee, _) = &temporary.kind else {
            return false;
        };
        let templates = CalledTemplates::new(self.rules.program(), self.rules.plan());
        let is_borrowed =
            matches!(path, [.., lender, _] if matches!(lender.kind, TypedExprKind::Borrow(..)));
        is_borrowed
            && (templates.of(callee))
                .is_some_and(|template| BorrowedIndex::place(&template.template).is_some())
    }

    fn is_constant(self, temporary: &TypedExpr) -> bool {
        let constants = PromotedConstants::new(self.rules.program());
        self.rules.drops_plainly(&temporary.ty) && constants.is_promoted(temporary)
    }

    fn may_drop_with_effect(self, temporary: &TypedExpr) -> bool {
        !self.rules.drops_plainly(&temporary.ty) || self.lends_a_dropping_part(temporary)
    }

    fn lends_a_dropping_part(self, temporary: &TypedExpr) -> bool {
        self.rules.program().type_holds_borrow(&temporary.ty)
            && (temporary.children().into_iter())
                .filter(|part| !part.is_place() && !matches!(part.kind, TypedExprKind::Leaf(_)))
                .any(|part| self.may_drop_with_effect(part))
    }

    fn borrow_ends_along(self, path: &[&TypedExpr]) -> bool {
        let stored = StoredBorrow::new(self.rules, self.names);
        let mut carried = CarriedType::Free;
        for start in (0..path.len() - 1).rev() {
            if stored.outlasts_its_statement(path, start, &carried) {
                return false;
            }
            match BorrowStep::along(self.rules, &path[start..], carried) {
                BorrowStep::Carries(into_parent) => carried = into_parent,
                BorrowStep::Ends => return true,
                BorrowStep::Escapes => return false,
            }
        }
        self.names.end_their_borrows(self.rules, carried)
    }
}

#[cfg(test)]
mod tests {
    use super::ReleasedTemporary;
    use crate::emit::bound_names::BoundNames;
    use crate::emit::owner_rules::OwnerRules;
    use crate::emit::test_program::TestProgram;
    use crate::types::{TypedBinder, TypedExpr, TypedExprKind, TypedLambda};

    struct ReleaseFixture {
        program: TestProgram,
    }

    impl ReleaseFixture {
        const TEMPORARY: &'static str = "(make-file)";
        const PLAIN_TEMPORARY: &'static str = "(make-text)";
        const SOURCE: &'static str = "
            (deftype file (rust \"std::fs::File\"))
            (def make-file (rust \"std::fs::File::open(\\\"a\\\").unwrap()\" (fn () file)))
            (type make-text (fn () string))
            (defn make-text () (str \"a\"))
            (type peek (fn ((ref file)) (ref file)))
            (defn peek (f) f)
            (type text-of (fn ((ref string)) (ref string)))
            (defn text-of (t) t)
            (type pick (where ('a 'b) (fn ((ref 'a file) (ref 'b str)) (ref 'b str))))
            (defn pick (f text) text)
            (def in-a-block (rust \"{{ let _ = 1; ({0}, {1}) }}\"
              (where ('a 'b) (fn ((ref 'a file) (ref 'b str)) (pair (ref 'a file) (ref 'b str))))))
            (defn enclosed () (local x (in-a-block (peek (make-file)) \"s\")) 1)
            (def twice (rust \"{{ let _ = ({0}, {0}); {1} }}\"
              (where ('a 'b) (fn ((ref 'a file) (ref 'b str)) (ref 'b str)))))
            (defstruct cover :held (ref file))
            (type cover-file (fn ((ref cover)) (ref file)))
            (defn cover-file (c) (:held c))
            (defn unused () (local x (peek (make-file))) 1)
            (defn unused-plain () (local x (text-of (make-text))) 1)
            (defn used () (local x (peek (make-file))) (println (free x)) 1)
            (type free (fn ((ref file)) int))
            (defn free (f) 1)
            (defn untied () (local x (pick (make-file) \"s\")) (len x))
            (defn untied-in-a-bound-argument () (local x (twice (make-file) \"s\")) (len x))
            (defn untied-tail ()
              (local x (pick (do (make-text) (peek (make-file))) \"s\")) (len x))
            (defn branch (flag) (local x (if flag (some (peek (make-file))) none)) 1)
            (defn tested ()
              (local x (if (match (some (peek (make-file))) ((some f) true) (none false)) \"s\" \"t\"))
              (len x))
            (defn covered () (local x (cover-file (->cover :held (peek (make-file))))) 1)
            (defn unused-arm ()
              (local x (let-match ((pair _ k) (pair (peek (make-file)) (make-text))) k)) (len x))
            (defn used-arm ()
              (local x (let-match ((pair f _) (pair (peek (make-file)) \"s\")) f)) (free x))
            (defn unused-argument ()
              (local x ((fn (f text) text) (peek (make-file)) \"s\")) (len x))
            (defn used-argument ()
              (local x ((fn (f) f) (peek (make-file)))) (free x))
            (defstruct point :x int)
            (type point-of (fn ((ref point)) (ref point)))
            (defn point-of (p) p)
            (defn constant () (local x (point-of (->point :x 1))) (:x x))
            (defstruct loud :size int)
            (impl destructor loud (drop (self) (println (:size self))))
            (type loud-of (fn ((ref loud)) (ref loud)))
            (defn loud-of (l) l)
            (defn dropping-constant () (local x (loud-of (->loud :size 1))) (:size x))
            (defn written-block ()
              (local x (the (ref file) (peek (make-file)))) (free x))
            (type pages (fn () (vec string)))
            (defn pages () (vec (str \"a\")))
            (type same (where (t) (fn ((ref t)) (ref t))))
            (defn same (t) t)
            (defn item () (local x (same (ref (at (pages) 0)))) 1)
            (defn lent-file () (local x (same (ref (make-file)))) 1)
            (defn read-item () (local x (same (at (pages) 0))) 1)
            (defn unreached-local ()
              (local x (do (local f (peek (make-file))) (println (free f)) \"s\")) (len x))
            (defn reached-local ()
              (local x (do (local f (peek (make-file))) f)) (free x))
            (defn unreached-arm-local (flag)
              (local x (match flag (true (local f (peek (make-file))) (println (free f)) \"s\") (false \"t\")))
              (len x))
            (defn several-arms ()
              (local x (match (some (peek (make-file))) ((some f) \"s\") (none \"t\"))) (len x))
            (defn arm-that-returns ()
              (local x (match (some (peek (make-file))) ((some f) (some f)) (none none))) 1)
            (defn arms-that-store-inside ()
              (local x (match (some (peek (make-file)))
                ((some f) (local v (vec)) (push! v f) (println (len v)) \"s\") (none \"t\")))
              (len x))
            (defn arm-that-stores ()
              (local v (vec))
              (local x (match (some (peek (make-file))) ((some f) (push! v f) \"s\") (none \"t\")))
              (len v))
            (defn put! (kept item) (push! kept item) item)
            (defstruct named :file file :name string)
            (defstruct marked :file (ref file) :name string)
            (impl destructor marked (drop (self) (println (free (:file self)))))
            (defstruct noted :file (ref file) :name string)
            (defn field-of-a-temporary ()
              (local x (text-of (:name (->named :file (make-file) :name (make-text))))) (len x))
            (defn field-beside-a-read-by-a-destructor ()
              (local x (text-of (:name (->marked :file (peek (make-file)) :name (make-text))))) (len x))
            (defn field-of-a-borrowed-owner ()
              (local x (text-of (:name (same (ref (->noted :file (peek (make-file)) :name (make-text)))))))
              (len x))
            (defn copied-out-of-a-borrow ()
              (local x (deref (same (ref (->opened :file (peek (make-file))))))) (free (:file x)))
            (defn plain-result-of-a-closure ()
              (local f (fn (g) (free g)))
              (local x (pair (f (peek (make-file))) \"s\")) (len (second x)))
            (defn plain-part-of-an-unknown-result ()
              (local f (fn ((g (ref file))) (some (pair (free g) (peek g)))))
              (local x (pair (match (f (peek (make-file))) ((some (pair n _)) n) (none 2)) \"s\"))
              (len (second x)))
            (defn plain-name-of-an-unknown-result ()
              (local f (fn ((g (ref file))) (pair (free g) (peek g))))
              (local x (let-match ((pair n _) (f (peek (make-file)))) n))
              (+ x 1))
            (defenum (side a) (left a) (right a))
            (defn arms-that-return-another-part ()
              (local x (second (match (side/left (peek (make-file)))
                ((side/left l) (pair (some l) none))
                ((side/right r) (pair none (some r))))))
              (some? x))
            (defn stored-outside-and-never-read ()
              (local v (vec))
              (local x (do (local g (peek (make-file))) (println (free (put! v g))) 1))
              x)
            (defn field-in-a-variant ()
              (local x (some (:name (->named :file (make-file) :name (make-text))))) (some? x))
            (defn field-in-a-pair ()
              (local x (pair (:name (->named :file (make-file) :name (make-text))) 1)) (second x))
            (def shown (rust \"std::convert::identity({0})\"
              (where ('a) (fn ((ref 'a string)) (ref 'a string)))))
            (defn field-in-a-template ()
              (local x (shown (:name (->named :file (make-file) :name (make-text))))) (len x))
            (defn field-in-a-call ()
              (local x (text-of (:name (->named :file (make-file) :name (make-text))))) (len x))
            (defstruct opened :file (ref file))
            (def fill! (rust \"{{ {0}.file = {1}; {1} }}\"
              (where ('a) (fn ((mut opened) (ref 'a file)) (ref 'a file)))))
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
            (deftype (sink item) (rust \"std::io::BufWriter<{0}>\"))
            (def sink-into (rust \"todo!()\" (where (a) (fn (a) (sink a)))))
            (def sink! (rust \"std::convert::identity(({0}, {1})).1\" (where (a) (fn ((mut (sink a)) a) a))))
            (defn stored-in-a-value-that-drops (f)
              (local v (sink-into (peek f)))
              (local x (sink! v (peek (make-file))))
              1)
            (type tag (fn ((ref file)) (pair (ref file) int)))
            (defn tag (f) (pair f 1))
            (defn number-of-a-tag ()
              (local x (let-match ((pair _ k) (tag (peek (make-file)))) (+ k 1)))
              x)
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
            (defn bound-in-the-second-arm (n)
              (local x (match n (1 \"a\") (_ (local g (peek (make-file))) \"s\")))
              (len x))
            (defn stored-for-nothing ()
              (local v (vec)) (println (len v)) (local x (put! v (peek (make-file)))) 1)
            (defn stored-and-read-at-once ()
              (local v (vec)) (local x (pair (put! v (peek (make-file))) (len v))) 1)
            (defn stored-in-a-temporary ()
              (local x (put! (vec) (peek (make-file)))) 1)
            (defn main ())";

        fn new() -> Self {
            Self {
                program: TestProgram::with_inferred_modes(Self::SOURCE),
            }
        }

        fn releases(&self, function: &str, temporary: &str) -> bool {
            let value = self.program.last_let_value(function);
            let names = BoundNames::AlwaysUsed;
            self.releases_for(function, &self.path_to(value, temporary), names)
        }

        fn releases_when_unbound(&self, function: &str, temporary: &str) -> bool {
            let value = self.program.last_let_value(function);
            let names = BoundNames::Unbound;
            self.releases_for(function, &self.path_to(value, temporary), names)
        }

        fn releases_for<'a>(
            &'a self,
            function: &str,
            path: &[&TypedExpr],
            names: BoundNames<'a, 'a>,
        ) -> bool {
            let plan = Box::leak(Box::new(self.program.plan()));
            let definition = self.program.definition(function);
            let rules = OwnerRules::new(self.program.program(), plan, definition);
            ReleasedTemporary::new(&rules, names).is_last_of(path)
        }

        fn used_binder(&self) -> &TypedBinder {
            let call = self.program.last_let_value("used-argument");
            let lambda = TypedLambda::inlinable_literal(TestProgram::callee(call));
            &lambda.expect("the callee is a literal").params[0]
        }

        fn releases_value<'a>(
            &'a self,
            function: &str,
            temporary: &str,
            names: BoundNames<'a, 'a>,
        ) -> bool {
            let call = self.program.last_let_value("used-argument");
            let plan = Box::leak(Box::new(self.program.plan()));
            let rules = OwnerRules::new(self.program.program(), plan, call);
            let value = self.program.last_let_value(function);
            let path = self.path_to(value, temporary);
            ReleasedTemporary::new(&rules, names).is_last_of(&path)
        }

        fn path_to<'e>(&self, expr: &'e TypedExpr, temporary: &str) -> Vec<&'e TypedExpr> {
            let is_built = matches!(
                expr.kind,
                TypedExprKind::Call(..) | TypedExprKind::Struct(_)
            );
            if is_built && self.program.text(expr) == temporary {
                return vec![expr];
            }
            for child in expr.children() {
                let mut path = self.path_to(child, temporary);
                if !path.is_empty() {
                    path.insert(0, expr);
                    return path;
                }
            }
            Vec::new()
        }

        fn assert_released(function: &str) {
            assert!(
                Self::new().releases(function, Self::TEMPORARY),
                "{function}"
            );
        }

        fn assert_kept(function: &str) {
            assert!(
                !Self::new().releases_when_unbound(function, Self::TEMPORARY),
                "{function}"
            );
        }
    }

    #[test]
    fn a_used_name_whose_type_holds_no_borrow_releases_the_temporary() {
        ReleaseFixture::assert_released("number-of-a-tag");
    }

    #[test]
    fn a_used_name_keeps_the_temporary() {
        assert!(!ReleaseFixture::new().releases("used", ReleaseFixture::TEMPORARY));
    }

    #[test]
    fn an_unbound_value_releases_the_temporary() {
        let fixture = ReleaseFixture::new();
        assert!(fixture.releases_when_unbound("unused", ReleaseFixture::TEMPORARY));
    }

    #[test]
    fn a_plain_temporary_is_kept_without_a_use() {
        let fixture = ReleaseFixture::new();
        assert!(!fixture.releases_when_unbound("unused-plain", ReleaseFixture::PLAIN_TEMPORARY));
    }

    #[test]
    fn a_plain_value_around_a_dropping_temporary_is_released_with_it() {
        let cover = "(->cover :held (peek (make-file)))";
        let fixture = ReleaseFixture::new();
        let value = fixture.program.last_let_value("covered");
        let argument = value.children()[1];
        assert_eq!(fixture.program.text(argument), cover);
        assert!(fixture.releases_for("covered", &[value, argument], BoundNames::Unbound));
    }

    #[test]
    fn an_untied_argument_releases_the_temporary() {
        ReleaseFixture::assert_released("untied");
    }

    #[test]
    fn an_argument_within_a_block_of_the_template_keeps_the_temporary() {
        ReleaseFixture::assert_kept("enclosed");
    }

    #[test]
    fn an_argument_that_the_template_binds_keeps_the_temporary() {
        ReleaseFixture::assert_kept("untied-in-a-bound-argument");
    }

    #[test]
    fn a_tail_inside_an_untied_argument_keeps_the_temporary() {
        ReleaseFixture::assert_kept("untied-tail");
    }

    #[test]
    fn a_branch_keeps_the_temporary() {
        ReleaseFixture::assert_kept("branch");
    }

    #[test]
    fn a_block_with_a_written_type_leaves_the_temporary_to_the_outer_names() {
        let fixture = ReleaseFixture::new();
        assert!(fixture.releases_when_unbound("written-block", ReleaseFixture::TEMPORARY));
        assert!(!fixture.releases("written-block", ReleaseFixture::TEMPORARY));
    }

    #[test]
    fn a_test_releases_the_temporary() {
        ReleaseFixture::assert_released("tested");
    }

    #[test]
    fn an_unused_name_of_an_inner_form_releases_the_temporary() {
        ReleaseFixture::assert_released("unused-arm");
        ReleaseFixture::assert_released("unused-argument");
    }

    #[test]
    fn a_used_name_of_an_inner_form_keeps_the_temporary() {
        ReleaseFixture::assert_kept("used-arm");
        ReleaseFixture::assert_kept("used-argument");
    }

    #[test]
    fn a_local_that_the_block_does_not_return_releases_the_temporary() {
        ReleaseFixture::assert_released("unreached-local");
        ReleaseFixture::assert_released("unreached-arm-local");
    }

    #[test]
    fn a_local_that_the_block_returns_keeps_the_temporary() {
        ReleaseFixture::assert_kept("reached-local");
    }

    #[test]
    fn a_match_whose_arms_only_read_the_borrow_releases_the_temporary() {
        ReleaseFixture::assert_released("several-arms");
        ReleaseFixture::assert_released("arms-that-store-inside");
    }

    #[test]
    fn a_match_with_an_arm_that_returns_the_borrow_leaves_the_temporary_to_the_outer_names() {
        let fixture = ReleaseFixture::new();
        let temporary = ReleaseFixture::TEMPORARY;
        assert!(fixture.releases_when_unbound("arm-that-returns", temporary));
        assert!(!fixture.releases("arm-that-returns", temporary));
    }

    #[test]
    fn a_match_with_an_arm_that_stores_the_borrow_keeps_the_temporary() {
        ReleaseFixture::assert_kept("arm-that-stores");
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
            ReleaseFixture::assert_kept(function);
        }
    }

    #[test]
    fn a_call_that_stores_the_borrow_in_a_name_of_an_inner_block_releases_the_temporary() {
        ReleaseFixture::assert_released("stored-in-an-inner-block");
    }

    #[test]
    fn a_local_of_a_later_arm_that_the_value_leaves_out_releases_the_temporary() {
        ReleaseFixture::assert_released("bound-in-the-second-arm");
    }

    #[test]
    fn a_call_that_stores_the_borrow_in_a_name_no_longer_used_releases_the_temporary() {
        let fixture = ReleaseFixture::new();
        for function in [
            "stored-for-nothing",
            "stored-and-read-at-once",
            "stored-in-a-temporary",
        ] {
            assert!(
                fixture.releases_when_unbound(function, ReleaseFixture::TEMPORARY),
                "{function}"
            );
        }
    }

    #[test]
    fn a_constant_stays_in_place_for_a_parameter() {
        let fixture = ReleaseFixture::new();
        let names = BoundNames::Parameter(fixture.used_binder());
        let released = fixture.releases_value("constant", "(->point :x 1)", names);
        assert!(released);
    }

    #[test]
    fn a_constant_that_a_local_borrows_gets_an_owner() {
        let fixture = ReleaseFixture::new();
        let names = BoundNames::Local(fixture.used_binder());
        let released = fixture.releases_value("constant", "(->point :x 1)", names);
        assert!(!released);
    }

    #[test]
    fn a_constant_of_an_escaping_borrow_stays_in_place() {
        let fixture = ReleaseFixture::new();
        let value = fixture.program.last_let_value("constant");
        let plan = fixture.program.plan();
        let rules = OwnerRules::new(fixture.program.program(), &plan, value);
        let released =
            ReleasedTemporary::new(&rules, BoundNames::AlwaysUsed).of_an_escaping_borrow();
        assert!(released.is_last_of(&fixture.path_to(value, "(->point :x 1)")));
    }

    #[test]
    fn an_item_that_a_borrow_reads_in_place_stays_and_its_vector_does_not() {
        let fixture = ReleaseFixture::new();
        let names = || BoundNames::Parameter(fixture.used_binder());
        assert!(fixture.releases_value("item", "(at (pages) 0)", names()));
        assert!(!fixture.releases_value("item", "(pages)", names()));
        assert!(!fixture.releases_value("read-item", "(at (pages) 0)", names()));
        assert!(!fixture.releases_value("lent-file", "(make-file)", names()));
    }

    #[test]
    fn a_constant_that_drops_with_effect_gets_an_owner() {
        let fixture = ReleaseFixture::new();
        let names = BoundNames::Parameter(fixture.used_binder());
        assert!(!fixture.releases_value("dropping-constant", "(->loud :size 1)", names));
    }

    #[test]
    fn a_borrowed_field_keeps_what_its_owner_still_reads() {
        let fixture = ReleaseFixture::new();
        let owner = "(->named :file (make-file) :name (make-text))";
        assert!(!fixture.releases("field-of-a-temporary", owner));
        for function in [
            "field-beside-a-read-by-a-destructor",
            "field-of-a-borrowed-owner",
        ] {
            assert!(
                !fixture.releases(function, ReleaseFixture::TEMPORARY),
                "{function}"
            );
        }
    }

    #[test]
    fn a_value_copied_out_of_a_borrow_releases_the_borrowed_place() {
        let fixture = ReleaseFixture::new();
        let place = "(->opened :file (peek (make-file)))";
        assert!(fixture.releases("copied-out-of-a-borrow", place));
    }

    #[test]
    fn a_plain_result_of_an_unknown_call_releases_the_temporary() {
        let fixture = ReleaseFixture::new();
        for function in [
            "plain-result-of-a-closure",
            "plain-part-of-an-unknown-result",
            "plain-name-of-an-unknown-result",
        ] {
            assert!(
                fixture.releases(function, ReleaseFixture::TEMPORARY),
                "{function}"
            );
        }
    }

    #[test]
    fn arms_that_return_the_borrow_in_another_part_keep_the_temporary() {
        let fixture = ReleaseFixture::new();
        let function = "arms-that-return-another-part";
        assert!(!fixture.releases(function, ReleaseFixture::TEMPORARY));
    }

    #[test]
    fn a_block_that_stores_the_borrow_in_an_unread_name_releases_the_temporary() {
        let fixture = ReleaseFixture::new();
        assert!(fixture.releases("stored-outside-and-never-read", ReleaseFixture::TEMPORARY));
    }

    #[test]
    fn an_owner_that_rust_extends_stays_in_place_for_a_parameter() {
        let fixture = ReleaseFixture::new();
        let owner = "(->named :file (make-file) :name (make-text))";
        let releases = |function: &str| {
            let names = BoundNames::Parameter(fixture.used_binder());
            fixture.releases_value(function, owner, names)
        };
        assert!(releases("field-in-a-variant"));
        assert!(releases("field-in-a-pair"));
        assert!(!releases("field-in-a-call"));
        assert!(!releases("field-in-a-template"));
    }
}
