use std::collections::BTreeSet;

use crate::core::BindingId;
use crate::types::owners::ReferencedResults;
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub struct BodySearch<'p, 'u> {
    program: &'p TypedProgram,
    used_traits: &'u mut BTreeSet<BindingId>,
    finds_a_referenced_borrow: bool,
}

impl<'p, 'u> BodySearch<'p, 'u> {
    pub fn new(program: &'p TypedProgram, used_traits: &'u mut BTreeSet<BindingId>) -> Self {
        Self {
            program,
            used_traits,
            finds_a_referenced_borrow: false,
        }
    }

    pub fn of(mut self, body: &TypedExpr) -> Self {
        self.visit(body);
        self
    }

    pub fn finds_a_referenced_borrow(&self) -> bool {
        self.finds_a_referenced_borrow
    }

    fn visit(&mut self, expr: &TypedExpr) {
        self.used_traits.extend(self.called_trait(expr));
        self.finds_a_referenced_borrow |=
            ReferencedResults::borrows_given_by(expr).next().is_some();
        for child in expr.children() {
            self.visit(child);
        }
    }

    fn called_trait(&self, expr: &TypedExpr) -> Option<BindingId> {
        if let TypedExprKind::Call(callee, _) = &expr.kind
            && let TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) = &callee.kind
            && let Some(info) = self.program.declarations.traits().methods().get(binding)
            && info.receiver.is_some()
        {
            Some(info.trait_binding)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::BodySearch;
    use crate::emit::test_program::TestProgram;

    struct SearchFixture;

    impl SearchFixture {
        fn finds_a_referenced_borrow(source: &'static str) -> bool {
            let program = TestProgram::new(source);
            BodySearch::new(program.program(), &mut BTreeSet::new())
                .of(program.definition("size"))
                .finds_a_referenced_borrow()
        }
    }

    #[test]
    fn a_reference_to_a_borrow_ends_a_block() {
        assert!(SearchFixture::finds_a_referenced_borrow(
            "(type size (fn ((ref str)) int))
             (defn size (text) (len (do (ref text))))
             (defn main () (println (size \"a\")))"
        ));
    }

    #[test]
    fn a_borrow_ends_a_block() {
        assert!(!SearchFixture::finds_a_referenced_borrow(
            "(type size (fn ((ref str)) int))
             (defn size (text) (len (do text)))
             (defn main () (println (size \"a\")))"
        ));
    }
}
