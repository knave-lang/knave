use super::borrow_end::BorrowEnd;
use super::bound_names::BoundNames;
use super::drop_effect::DropEffect;
use super::enclosing_form::EnclosingForm;
use super::expected_type::ExpectedType;
use super::extended_owner::ExtendedOwner;
use super::followed_borrow::FollowedBorrow;
use super::method_receivers::MethodReceivers;
use crate::emit::called_templates::CalledTemplates;
use crate::emit::owner_rules::OwnerRules;
use crate::ownership::PromotedConstants;
use crate::types::{TypedExpr, TypedExprKind};

#[derive(Clone, Copy)]
pub struct ReleasedTemporary<'r, 'p> {
    rules: &'r OwnerRules<'p>,
    names: BoundNames<'r, 'p>,
    spared: SparedTemporaries,
    owner: Option<usize>,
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
            owner: None,
        }
    }

    pub fn of_an_escaping_borrow(self) -> Self {
        Self {
            spared: SparedTemporaries::None,
            ..self
        }
    }

    pub fn of_a_value_owned_from(self, owner: usize) -> Self {
        Self {
            owner: Some(owner),
            ..self
        }
    }

    pub fn borrow_end(self, path: &[&TypedExpr]) -> BorrowEnd {
        if MethodReceivers::new(self.rules).may_give_an_owned_value_along(path) {
            self.unsure_end(path)
        } else {
            self.typed_end(path)
        }
    }

    fn unsure_end(self, path: &[&TypedExpr]) -> BorrowEnd {
        let is_a_reference = (path.last()).is_some_and(|temporary| temporary.ty.is_reference());
        if MethodReceivers::is_copied_out_of_a_borrow(path) {
            BorrowEnd::InPlace
        } else if !self.leaves_lasting_values_in_place(path) {
            BorrowEnd::BeyondTheValue
        } else if is_a_reference {
            BorrowEnd::InPlace
        } else {
            self.typed_end(path)
        }
    }

    fn typed_end(self, path: &[&TypedExpr]) -> BorrowEnd {
        let Some(temporary) = path.last() else {
            return BorrowEnd::BeyondTheValue;
        };
        if self.lasts_as_long_as_its_owner(path) || self.is_an_item_of_a_called_closure(path) {
            return BorrowEnd::BeyondTheValue;
        }
        if self.leaves_lasting_values_in_place(path) && self.outlasts_its_borrow(temporary, path) {
            return BorrowEnd::InPlace;
        }
        if self.needs_no_following(temporary, path) {
            BorrowEnd::BeyondTheValue
        } else {
            self.followed_end(path)
        }
    }

    fn is_an_item_of_a_called_closure(self, path: &[&TypedExpr]) -> bool {
        path.split_last().is_some_and(|(temporary, outside)| {
            self.is_an_item(temporary)
                && ExtendedOwner::new(self.rules).is_in_a_called_closure(outside)
        })
    }

    fn needs_no_following(self, temporary: &TypedExpr, path: &[&TypedExpr]) -> bool {
        let is_spared = self.spared == SparedTemporaries::Plain && self.drops_plainly(temporary);
        is_spared || self.needs_its_own_owner(temporary, path)
    }

    fn needs_its_own_owner(self, temporary: &TypedExpr, path: &[&TypedExpr]) -> bool {
        temporary.ty.is_reference()
            && (self.lends_a_kept_part(temporary, path)
                || self.may_take_another_type_in_place(temporary, path))
    }

    fn may_take_another_type_in_place(self, temporary: &TypedExpr, path: &[&TypedExpr]) -> bool {
        !self.names.leave_lasting_values_in_place()
            && !matches!(temporary.kind, TypedExprKind::Borrow(..))
            && (self.is_an_item(temporary) || ExpectedType::new(self.rules).may_differ_at(path))
    }

    fn lends_a_kept_part(self, temporary: &TypedExpr, path: &[&TypedExpr]) -> bool {
        (DropEffect::new(self.rules).parts_with_one(temporary)).any(|part| {
            let end = self.borrow_end(&[path, &[part]].concat());
            matches!(end, BorrowEnd::BeyondTheValue)
        })
    }

    fn lasts_as_long_as_its_owner(self, path: &[&TypedExpr]) -> bool {
        self.owner.is_some_and(|owner| {
            !FollowedBorrow::along(self.rules, &path[owner..])
                .into_carried()
                .is_free()
        })
    }

    fn leaves_lasting_values_in_place(self, path: &[&TypedExpr]) -> bool {
        self.spared == SparedTemporaries::None
            || self.names.leave_lasting_values_in_place()
            || MethodReceivers::is_copied_out_of_a_borrow(path)
    }

    fn outlasts_its_borrow(self, temporary: &TypedExpr, path: &[&TypedExpr]) -> bool {
        self.is_constant(temporary)
            || self.is_an_item_lent_in_place(temporary, path)
            || ExtendedOwner::new(self.rules).ends(path)
    }

    fn is_an_item_lent_in_place(self, temporary: &TypedExpr, path: &[&TypedExpr]) -> bool {
        let is_borrowed =
            matches!(path, [.., lender, _] if matches!(lender.kind, TypedExprKind::Borrow(..)));
        is_borrowed && self.is_an_item(temporary)
    }

    fn is_an_item(self, temporary: &TypedExpr) -> bool {
        CalledTemplates::new(self.rules.program(), self.rules.plan()).read_an_item(temporary)
    }

    fn is_constant(self, temporary: &TypedExpr) -> bool {
        let constants = PromotedConstants::new(self.rules.program());
        self.rules.drops_plainly(&temporary.ty) && constants.is_promoted(temporary)
    }

    fn drops_plainly(self, temporary: &TypedExpr) -> bool {
        DropEffect::new(self.rules).is_absent_from(temporary)
    }

    fn followed_end(self, path: &[&TypedExpr]) -> BorrowEnd {
        let owner = self.owner.unwrap_or(0);
        let borrow = FollowedBorrow::along_a_value_owned_from(owner, self.rules, path);
        let form = borrow.end();
        if self.names.end(self.rules, borrow) {
            return BorrowEnd::InPlace;
        }
        form.map(|end| EnclosingForm::where_a_borrow_ends(self.rules, path, end))
            .filter(|form| form.position() >= owner && form.can_hold_the_owner())
            .map(EnclosingForm::position)
            .filter(|form| !self.ends_with_the_value(path, *form))
            .map_or(BorrowEnd::BeyondTheValue, BorrowEnd::WithinForm)
    }

    fn ends_with_the_value(self, path: &[&TypedExpr], form: usize) -> bool {
        form == 0 && self.names.end_with(path[0])
    }
}

#[cfg(test)]
mod tests {
    use super::ReleasedTemporary;
    use crate::emit::owner_rules::OwnerRules;
    use crate::emit::released_temporaries::borrow_end::BorrowEnd;
    use crate::emit::released_temporaries::bound_names::BoundNames;
    use crate::emit::test_program::TestProgram;
    use crate::types::{TypedBinder, TypedExpr, TypedLambda};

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
            (def read-in-a-block (rust \"{{ let _ = {0}; {1} }}\"
              (where ('a 'b) (fn ((ref 'a file) (ref 'b str)) (ref 'b str)))))
            (defn untied-in-a-block ()
              (local x (read-in-a-block (peek (make-file)) \"s\")) (len x))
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
            (defn branch-that-ends (flag)
              (local x (pick (if flag (peek (make-file)) (peek (make-file))) \"s\")) (len x))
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
            (defstruct named :file file :name string)
            (defstruct marked :file (ref file) :name string)
            (impl destructor marked (drop (self) (println (free (:file self)))))
            (defstruct noted :file (ref file) :name string)
            (defn field-of-a-temporary ()
              (local x (text-of (:name (->named :file (make-file) :name (make-text))))) (len x))
            (defn field-beside-a-read-by-a-destructor ()
              (local x (text-of (:name (->marked :file (peek (make-file)) :name (make-text))))) (len x))
            (defn field-of-a-borrowed-destructor ()
              (local x (text-of (:name (ref (->marked :file (peek (make-file)) :name (make-text)))))) (len x))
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
            (type tag (fn ((ref file)) (pair (ref file) int)))
            (defn tag (f) (pair f 1))
            (defn number-of-a-tag ()
              (local x (let-match ((pair _ k) (tag (peek (make-file)))) (+ k 1)))
              x)
            (defn bound-in-the-second-arm (n)
              (local x (match n (1 \"a\") (_ (local g (peek (make-file))) \"s\")))
              (len x))
            (defstruct counted :file file :sizes (vec int))
            (defn item-copied-out ()
              (local x (deref (ref (at (:sizes (->counted :file (make-file) :sizes (vec 1 2))) 0)))) x)
            (defn text-copied-out ()
              (local x (deref (ref (ref (:text (->texted :file (make-file) :text \"a\")))))) (len x))
            (defstruct texted :file file :text (ref str))
            (defn part-of-an-item ()
              (local x (unwrap (some (ref (:name (at (vec (->named :file (make-file) :name (make-text))) 0))))))
              (len x))
            (defn main ())";

        fn new() -> Self {
            Self {
                program: TestProgram::checked(Self::SOURCE),
            }
        }

        fn releases(&self, function: &str, temporary: &str) -> bool {
            let value = self.program.last_let_value(function);
            let names = BoundNames::AlwaysUsed;
            self.releases_for(function, &self.program.path_to(value, temporary), names)
        }

        fn releases_when_unbound(&self, function: &str, temporary: &str) -> bool {
            let value = self.program.last_let_value(function);
            let names = BoundNames::Unbound;
            self.releases_for(function, &self.program.path_to(value, temporary), names)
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
            Self::is_in_place(ReleasedTemporary::new(&rules, names).borrow_end(path))
        }

        fn is_in_place(end: BorrowEnd) -> bool {
            matches!(end, BorrowEnd::InPlace)
        }

        fn used_binder(&self) -> &TypedBinder {
            self.first_parameter("used-argument")
        }

        fn unused_binder(&self) -> &TypedBinder {
            self.first_parameter("unused-argument")
        }

        fn first_parameter(&self, function: &str) -> &TypedBinder {
            let call = self.program.last_let_value(function);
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
            let path = self.program.path_to(value, temporary);
            Self::is_in_place(ReleasedTemporary::new(&rules, names).borrow_end(&path))
        }

        fn is_left_to_the_outer_code(function: &str) -> bool {
            let fixture = Self::new();
            let plan = fixture.program.plan();
            let definition = fixture.program.definition(function);
            let rules = OwnerRules::new(fixture.program.program(), &plan, definition);
            let value = fixture.program.last_let_value(function);
            let path = fixture.program.path_to(value, Self::TEMPORARY);
            let released = ReleasedTemporary::new(&rules, BoundNames::Unbound);
            matches!(released.borrow_end(&path), BorrowEnd::BeyondTheValue)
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
    fn an_untied_argument_within_a_block_of_the_template_releases_the_temporary() {
        ReleaseFixture::assert_released("untied-in-a-block");
    }

    #[test]
    fn an_argument_that_the_template_binds_is_left_to_the_statement_that_binds_it() {
        ReleaseFixture::assert_released("untied-in-a-bound-argument");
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
    fn a_borrow_that_an_arm_stores_outside_does_not_end_with_the_match() {
        assert!(ReleaseFixture::is_left_to_the_outer_code("arm-that-stores"));
        assert!(!ReleaseFixture::is_left_to_the_outer_code(
            "branch-that-ends"
        ));
    }

    #[test]
    fn a_local_of_a_later_arm_that_the_value_leaves_out_releases_the_temporary() {
        ReleaseFixture::assert_released("bound-in-the-second-arm");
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
        let path = fixture.program.path_to(value, "(->point :x 1)");
        assert!(ReleaseFixture::is_in_place(released.borrow_end(&path)));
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
            "field-of-a-borrowed-destructor",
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
    fn a_part_that_a_deref_copies_out_of_a_written_borrow_releases_its_owner() {
        let fixture = ReleaseFixture::new();
        let counted = "(->counted :file (make-file) :sizes (vec 1 2))";
        let texted = "(->texted :file (make-file) :text \"a\")";
        assert!(fixture.releases("item-copied-out", counted));
        assert!(fixture.releases("text-copied-out", texted));
    }

    #[test]
    fn a_part_of_an_item_releases_the_item_only_without_a_use() {
        let fixture = ReleaseFixture::new();
        let item = "(at (vec (->named :file (make-file) :name (make-text))) 0)";
        let releases = |names| fixture.releases_value("part-of-an-item", item, names);
        assert!(releases(BoundNames::Parameter(fixture.unused_binder())));
        assert!(!releases(BoundNames::Parameter(fixture.used_binder())));
        assert!(!releases(BoundNames::Local(fixture.unused_binder())));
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
