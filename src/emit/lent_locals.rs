use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::types::owners::{LendingExpression, Loan, TemporaryScope};
use crate::types::{
    TypedBlock, TypedBodyItem, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram, TypedStructExpr,
};

pub struct LentLocals<'p, 'b> {
    program: &'p TypedProgram,
    values: FxHashMap<BindingId, &'b TypedExpr>,
    lent: FxHashSet<BindingId>,
    lends_a_temporary: bool,
}

impl<'p, 'b> LentLocals<'p, 'b> {
    pub fn of(program: &'p TypedProgram, block: &'b TypedBlock) -> FxHashSet<BindingId> {
        let mut search = Self::among(program, Self::bound_values(block));
        if let Some(tail) = block.tail() {
            search.flow(tail);
        }
        search.lent
    }

    pub fn stand_behind(
        program: &'p TypedProgram,
        values: FxHashMap<BindingId, &'b TypedExpr>,
        used: &[BindingId],
    ) -> bool {
        let mut search = Self::among(program, values);
        for local in used {
            search.flow_from_local(*local);
        }
        search.lends_a_temporary || !search.lent.is_empty()
    }

    fn among(program: &'p TypedProgram, values: FxHashMap<BindingId, &'b TypedExpr>) -> Self {
        Self {
            program,
            values,
            lent: FxHashSet::default(),
            lends_a_temporary: false,
        }
    }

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
        if !self.program.type_holds_borrow(&expr.ty) {
            return;
        }
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.flow_from_local(*binding),
            _ => LendingExpression::new(expr)
                .for_each_loan(TemporaryScope::Binding, |loan| self.take(loan)),
        }
    }

    fn take(&mut self, loan: Loan<'b>) {
        match loan {
            Loan::Temporary(place) | Loan::Place(place, _) => self.lend(place),
            Loan::Operand(operand, _) => self.flow(operand),
            Loan::Through(borrow) => self.take(LendingExpression::new(borrow).loan_through()),
        }
    }

    fn lend(&mut self, place: &'b TypedExpr) {
        if place.ty.is_reference() {
            return self.flow(place);
        }
        match &place.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.lend_local(*binding),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => self.lend(owner),
            TypedExprKind::Leaf(_) | TypedExprKind::Deref(_) => self.flow(place),
            _ => {
                self.lends_a_temporary = true;
                self.flow(place);
            }
        }
    }

    fn lend_local(&mut self, binding: BindingId) {
        if self.values.contains_key(&binding) {
            self.lent.insert(binding);
        }
        self.flow_from_local(binding);
    }

    fn flow_from_local(&mut self, binding: BindingId) {
        if let Some(value) = self.values.get(&binding).copied() {
            self.flow(value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LentLocals;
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
            (type tried (fn ((ref str)) (result int io-error)))
            (defn tried (name)
              (local t (do (local page (make-page name)) (try (checked (title-of (ref page))))))
              (ok (len t)))
            (defn nested (name)
              (local t (do (local title (do (local page (make-page name)) (title-of (ref page)))) title))
              t)
            (type limit int)
            (def limit 5)
            (defn holding-a-temporary (name)
              (local t (do (local title (title-of (ref (make-page name)))) title)) t)
            (type holding-a-constant (fn () (option int)))
            (defn holding-a-constant ()
              (local t (do (local size (ref limit)) size)) (some (deref t)))
            (type holding-a-dereference (fn ((ref int)) (option int)))
            (defn holding-a-dereference (n)
              (local t (do (local size (ref (deref n))) size)) (some (deref t)))
            (type holding-a-parameter (fn ((ref str)) (option int)))
            (defn holding-a-parameter (name)
              (local t (do (local title name) title)) (some (len t)))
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
            let mut names: Vec<_> = LentLocals::of(program, block)
                .into_iter()
                .map(|binding| program.bindings.get(binding).name())
                .collect();
            names.sort_unstable();
            names
        }

        fn stands_behind_the_locals_of(&self, function: &str) -> bool {
            let TypedExprKind::Control(TypedControl::Block(block)) =
                &self.program.last_let_value(function).kind
            else {
                panic!("the local's value is a block");
            };
            let values = LentLocals::bound_values(block);
            let used: Vec<_> = values.keys().copied().collect();
            LentLocals::stand_behind(self.program.program(), values, &used)
        }
    }

    #[test]
    fn a_written_borrow_lends_its_local() {
        assert_eq!(LentFixture::new().lent("written"), ["page"]);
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
    fn a_local_of_a_nested_block_is_not_lent_by_the_outer_block() {
        assert!(LentFixture::new().lent("nested").is_empty());
    }

    #[test]
    fn a_local_or_a_temporary_stands_behind_what_borrows_it() {
        let fixture = LentFixture::new();
        assert!(fixture.stands_behind_the_locals_of("through"));
        assert!(fixture.stands_behind_the_locals_of("holding-a-temporary"));
    }

    #[test]
    fn nothing_stands_behind_a_borrow_of_a_place_outside() {
        let fixture = LentFixture::new();
        assert!(!fixture.stands_behind_the_locals_of("holding-a-constant"));
        assert!(!fixture.stands_behind_the_locals_of("holding-a-dereference"));
        assert!(!fixture.stands_behind_the_locals_of("holding-a-parameter"));
    }
}
