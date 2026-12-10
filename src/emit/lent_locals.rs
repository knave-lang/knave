use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::types::{
    Borrow, PassedCall, TypedArgument, TypedBlock, TypedBodyItem, TypedControl, TypedExpr,
    TypedExprKind, TypedLeaf, TypedProgram, TypedStructExpr,
};

pub struct LentLocals<'p, 'b> {
    program: &'p TypedProgram,
    values: FxHashMap<BindingId, &'b TypedExpr>,
    lent: FxHashSet<BindingId>,
}

impl<'p, 'b> LentLocals<'p, 'b> {
    pub fn of(program: &'p TypedProgram, block: &'b TypedBlock) -> FxHashSet<BindingId> {
        let mut search = Self {
            program,
            values: FxHashMap::default(),
            lent: FxHashSet::default(),
        };
        search.flow_from_block(block);
        let mut lent = search.lent;
        lent.retain(|binding| Self::binds(block, *binding));
        lent
    }

    fn binds(block: &TypedBlock, binding: BindingId) -> bool {
        block
            .items
            .iter()
            .any(|item| matches!(item, TypedBodyItem::Let(binder, _) if binder.binding == binding))
    }

    fn flow_from_block(&mut self, block: &'b TypedBlock) {
        self.values
            .extend(block.items.iter().filter_map(|item| match item {
                TypedBodyItem::Let(binder, value) => Some((binder.binding, value)),
                TypedBodyItem::Expr(_) => None,
            }));
        if let Some(tail) = block.tail() {
            self.flow(tail);
        }
    }

    fn flow(&mut self, expr: &'b TypedExpr) {
        if self.program.type_holds_borrow(&expr.ty) {
            self.flow_from_parts(expr);
        }
    }

    fn flow_from_parts(&mut self, expr: &'b TypedExpr) {
        match &expr.kind {
            _ if let Some(call) = PassedCall::of(expr) => self.pass(call.arguments),
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.flow_from_local(*binding),
            TypedExprKind::Borrow(_, place) => self.lend(place),
            TypedExprKind::Struct(structure) => self.flow_from_structure(structure),
            TypedExprKind::Control(control) => self.flow_from_control(control),
            kind => self.flow_from_payload(kind),
        }
    }

    fn flow_from_payload(&mut self, kind: &'b TypedExprKind) {
        match kind {
            TypedExprKind::Variant(_, values, _) => {
                values.iter().for_each(|value| self.flow(value))
            }
            TypedExprKind::Try { value, .. } => self.flow(value),
            _ => {}
        }
    }

    fn flow_from_structure(&mut self, structure: &'b TypedStructExpr) {
        match structure {
            TypedStructExpr::Field(owner, _) => self.lend(owner),
            TypedStructExpr::New(_, fields) => {
                fields.iter().for_each(|(_, value)| self.flow(value));
            }
            _ => {}
        }
    }

    fn flow_from_control(&mut self, control: &'b TypedControl) {
        match control {
            TypedControl::Block(block) => self.flow_from_block(block),
            TypedControl::If(_, then, otherwise) => {
                self.flow(then);
                self.flow(otherwise);
            }
            TypedControl::Match(matched) => {
                self.flow(&matched.value);
                matched
                    .arms
                    .iter()
                    .for_each(|arm| self.flow_from_block(&arm.body));
            }
        }
    }

    fn pass(&mut self, arguments: &'b [TypedArgument]) {
        for argument in arguments {
            match argument.borrow {
                Borrow::Shared | Borrow::Mutable => self.lend(&argument.value),
                _ => self.flow(&argument.value),
            }
        }
    }

    fn lend(&mut self, place: &'b TypedExpr) {
        if place.ty.is_reference() {
            return self.flow(place);
        }
        match &place.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.lend_local(*binding),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => self.lend(owner),
            _ => self.flow(place),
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
}
