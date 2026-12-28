use rustc_hash::{FxHashMap, FxHashSet};

use super::followed_borrows::BorrowReach;
use super::followed_borrows::ClosureSearch;
use super::followed_borrows::FollowedCall;
use super::owner_rules::OwnerRules;
use crate::core::BindingId;
use crate::ownership::CarriedType;
use crate::types::owners::{LendingExpression, Loan, TemporaryScope};
use crate::types::{
    LentPlaces, PassedCall, TypedBlock, TypedBodyItem, TypedExpr, TypedExprKind, TypedLeaf,
    TypedStructExpr,
};

#[derive(Default)]
pub struct LentLocals {
    lent: FxHashSet<BindingId>,
}

impl LentLocals {
    pub fn of(rules: &OwnerRules<'_>, block: &TypedBlock, reach: &BorrowReach<'_, '_>) -> Self {
        let mut search = LentLocalSearch {
            rules,
            values: LentLocalSearch::bound_values(block),
            found: Self {
                lent: FxHashSet::default(),
            },
            followed: FxHashSet::default(),
        };
        if let Some(tail) = block.tail() {
            search.flow(tail);
        }
        let mut found = search.found;
        (found.lent).retain(|local| reach.lends_to_the_value(*local));
        found
    }

    pub fn is_empty(&self) -> bool {
        self.lent.is_empty()
    }

    pub fn lends(&self, local: BindingId) -> bool {
        self.lent.contains(&local)
    }
}

struct LentLocalSearch<'r, 'p, 'b> {
    rules: &'r OwnerRules<'p>,
    values: FxHashMap<BindingId, &'b TypedExpr>,
    found: LentLocals,
    followed: FxHashSet<BindingId>,
}

impl<'b> LentLocalSearch<'_, '_, 'b> {
    fn bound_values(block: &'b TypedBlock) -> FxHashMap<BindingId, &'b TypedExpr> {
        block
            .items
            .iter()
            .filter_map(|item| match item {
                TypedBodyItem::Let(binder, value) => Some((binder.binding, value)),
                TypedBodyItem::Expr(_) => None,
            })
            .collect()
    }

    fn flow(&mut self, expr: &'b TypedExpr) {
        if !self.rules.program().type_holds_borrow(&expr.ty) {
            return;
        }
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.flow_from_local(*binding),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label))
                if !LentPlaces::new(self.rules.program()).lends_field(
                    &owner.ty,
                    &label.name,
                    &expr.ty,
                ) =>
            {
                self.flow(owner)
            }
            _ if let Some(call) = PassedCall::of(expr) => self.flow_from_call(call),
            _ => LendingExpression::with_copied_borrows(expr, self.rules)
                .for_each_loan(TemporaryScope::Binding, |loan| self.take(loan)),
        }
    }

    fn flow_from_call(&mut self, call: PassedCall<'b>) {
        let closures = ClosureSearch::new(self.rules);
        let known = closures.functions();
        for (position, argument) in call.arguments.iter().enumerate() {
            let result = FollowedCall::new(known, call).result_of(position, CarriedType::Whole);
            if !result.is_free() {
                self.take(Loan::of_argument(argument));
            }
        }
    }

    fn take(&mut self, loan: Loan<'b>) {
        match loan {
            Loan::Temporary(place) | Loan::Place(place, _) => self.lend(place),
            Loan::Operand(operand, _) => self.flow(operand),
            Loan::Copied { value, .. } => self.flow(value),
            Loan::Called(called) => self.flow(called.closure),
            Loan::Through(borrow) => self.take(LendingExpression::new(borrow).loan_through()),
        }
    }

    fn lend(&mut self, place: &'b TypedExpr) {
        match &place.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) if !owner.ty.is_reference() => {
                self.lend(owner)
            }
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => self.flow(owner),
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.lend_local(*binding),
            _ => self.flow(place),
        }
    }

    fn lend_local(&mut self, binding: BindingId) {
        if self.values.contains_key(&binding) {
            self.found.lent.insert(binding);
        }
        self.flow_from_local(binding);
    }

    fn flow_from_local(&mut self, binding: BindingId) {
        if let Some(value) = self.values.get(&binding).copied()
            && self.followed.insert(binding)
        {
            self.flow(value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{BorrowReach, LentLocals};
    use crate::emit::owner_rules::OwnerRules;
    use crate::emit::test_program::TestProgram;
    use crate::types::{TypedControl, TypedExprKind};

    struct LentFixture {
        program: TestProgram,
    }

    impl LentFixture {
        const SOURCE: &str = "
            (defstruct page :title string)
            (defstruct shelf :page (ref page))
            (type make-page (fn ((ref str)) page))
            (defn make-page (name) (->page :title (str name)))
            (type title-of (fn ((ref page)) (ref str)))
            (defn title-of (p) (as-str (:title p)))
            (type keep (fn (page (ref str)) (ref str)))
            (defn keep (p text) text)
            (type cut (fn ((ref str) int) (ref str)))
            (defn cut (text size) (subs text 0 size))
            (type checked (fn ((ref str)) (result (ref str) io-error)))
            (defn checked (text) (ok text))
            (defn written (name)
              (local t (do (local page (make-page name)) (title-of (ref page)))) t)
            (defn copied (name)
              (local t (do (local page (make-page name)) (deref (ref (title-of (ref page)))))) t)
            (defn passed (name)
              (local t (do (local page (make-page name)) (title-of page))) t)
            (defn field (name)
              (local t (do (local page (make-page name)) (as-str (:title page)))) t)
            (defn moved (name)
              (local t (do (local page (make-page name)) (keep page name))) t)
            (defn counted (name)
              (local t (do (local size 1) (cut name size))) t)
            (defn through (name)
              (local t (do (local page (make-page name)) (local title (title-of (ref page))) title)) t)
            (defn branch (flag name)
              (local t (do (local page (make-page name)) (if flag (title-of (ref page)) \"none\"))) t)
            (defn matched (name)
              (local t (do (local page (make-page name)) (match (ref page) (found (title-of found))))) t)
            (defn variant (name)
              (local t (do (local page (make-page name)) (some (ref page)))) t)
            (defn structure (name)
              (local t (do (local page (make-page name)) (->shelf :page (ref page)))) t)
            (type apply-it (where (a b) (fn (a (fn (a) b)) b)))
            (defn apply-it (value change) (change value))
            (defn read-by-a-closure (name)
              (local t (do (local page (make-page name)) (apply-it (ref page) (fn (p) (println (:title p)) \"none\")))) t)
            (defn returned-by-a-closure (name)
              (local t (do (local page (make-page name)) (apply-it (ref page) (fn (p) (title-of p))))) t)
            (defn captured-by-a-closure (name)
              (local t (do (local page (make-page name)) (apply-it 1 (fn (n) (println n (:title page)) \"none\")))) t)
            (defn returned-from-a-capture (name)
              (local t (do (local page (make-page name)) (second (pair (ref page) (apply-it 1 (fn (n) (println n) (title-of (ref page)))))))) t)
            (type stash! (where ('a) (fn ((mut (vec (ref 'a page))) (ref 'a page)) unit)))
            (defn stash! (kept p) (push! kept p))
            (defn stored (name)
              (local t (do (local page (make-page name)) (local kept (vec)) (stash! (mut kept) page) (second (pair (ref page) (pop! kept))))) t)
            (defn returned-by-a-called-closure (name)
              (local t (do (local page (make-page name)) ((fn ((p (ref page))) (title-of p)) page))) t)
            (defn beside-a-called-closure (name (spare page))
              (local t (do (local page (make-page name)) (second (pair (ref page) ((fn ((p (ref page))) (title-of p)) spare))))) t)
            (defn part (name)
              (local t (do (local page (make-page name)) (second (pair (ref page) \"none\")))) t)
            (type tried (fn ((ref str)) (result int io-error)))
            (defn tried (name)
              (local t (do (local page (make-page name)) (try (checked (title-of (ref page))))))
              (ok (len t)))
            (defn nested (name)
              (local t (do (local title (do (local page (make-page name)) (title-of (ref page)))) title))
              t)
            (defn main ())";

        fn new() -> Self {
            Self {
                program: TestProgram::new(Self::SOURCE),
            }
        }

        fn lent(&self, function: &str) -> Vec<&str> {
            let TypedExprKind::Control(TypedControl::Block(block)) =
                &self.program.last_let_value(function).kind
            else {
                panic!("the local's value is a block");
            };
            let program = self.program.program();
            let plan = self.program.plan();
            let rules = OwnerRules::new(program, &plan, self.program.last_let_value(function));
            let value = self.program.last_let_value(function);
            let reach = BorrowReach::of(&rules, value, block);
            let mut names: Vec<_> = LentLocals::of(&rules, block, &reach)
                .lent
                .into_iter()
                .map(|binding| program.bindings.get(binding).name())
                .collect();
            names.sort_unstable();
            names
        }
    }

    #[test]
    fn a_written_borrow_lends_its_local() {
        assert_eq!(LentFixture::new().lent("written"), ["page"]);
    }

    #[test]
    fn a_borrow_copied_out_of_a_written_borrow_lends_its_local() {
        assert_eq!(LentFixture::new().lent("copied"), ["page"]);
    }

    #[test]
    fn a_borrowed_argument_lends_its_local() {
        assert_eq!(LentFixture::new().lent("passed"), ["page"]);
    }

    #[test]
    fn a_field_view_lends_the_field_owner() {
        assert_eq!(LentFixture::new().lent("field"), ["page"]);
    }

    #[test]
    fn a_moved_local_is_not_lent() {
        assert!(LentFixture::new().lent("moved").is_empty());
    }

    #[test]
    fn a_number_passed_by_value_is_not_lent() {
        assert!(LentFixture::new().lent("counted").is_empty());
    }

    #[test]
    fn a_local_lends_what_its_value_borrows() {
        assert_eq!(LentFixture::new().lent("through"), ["page"]);
    }

    #[test]
    fn a_branch_lends_its_local() {
        assert_eq!(LentFixture::new().lent("branch"), ["page"]);
    }

    #[test]
    fn a_matched_borrow_lends_its_local() {
        assert_eq!(LentFixture::new().lent("matched"), ["page"]);
    }

    #[test]
    fn a_variant_payload_lends_its_local() {
        assert_eq!(LentFixture::new().lent("variant"), ["page"]);
    }

    #[test]
    fn a_struct_field_lends_its_local() {
        assert_eq!(LentFixture::new().lent("structure"), ["page"]);
    }

    #[test]
    fn a_tried_call_lends_its_local() {
        assert_eq!(LentFixture::new().lent("tried"), ["page"]);
    }

    #[test]
    fn a_local_that_only_a_closure_or_another_part_borrows_is_not_lent() {
        let fixture = LentFixture::new();
        for function in [
            "read-by-a-closure",
            "captured-by-a-closure",
            "part",
            "beside-a-called-closure",
        ] {
            assert!(fixture.lent(function).is_empty(), "{function}");
        }
    }

    #[test]
    fn a_borrow_that_the_value_takes_from_another_place_lends_the_local() {
        assert_eq!(LentFixture::new().lent("stored"), ["page"]);
    }

    #[test]
    fn a_closure_that_returns_a_borrow_lends_the_local() {
        let fixture = LentFixture::new();
        for function in [
            "returned-by-a-closure",
            "returned-from-a-capture",
            "returned-by-a-called-closure",
        ] {
            assert_eq!(fixture.lent(function), ["page"], "{function}");
        }
    }

    #[test]
    fn a_local_of_a_nested_block_is_not_lent_by_the_outer_block() {
        assert!(LentFixture::new().lent("nested").is_empty());
    }
}
