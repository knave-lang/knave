use crate::emit::tree_position::TreePosition;
use crate::types::{TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind};

#[derive(Default)]
pub struct EnclosedForms {
    positions: Vec<TreePosition>,
}

impl EnclosedForms {
    pub fn add(&mut self, form: TreePosition) {
        if !self.positions.contains(&form) {
            self.positions.push(form);
        }
    }

    pub fn are_empty(&self) -> bool {
        self.positions.is_empty()
    }

    pub fn enclose_in(mut self, root: &mut TypedExpr) {
        self.positions
            .sort_by_key(|position| std::cmp::Reverse(position.depth()));
        for position in &self.positions {
            Self::enclose(position.node_mut(root));
        }
    }

    fn enclose(form: &mut TypedExpr) {
        let (ty, span) = (form.ty.clone(), form.span);
        let empty = TypedExpr {
            kind: Self::block(Vec::new()),
            ty,
            span,
        };
        let enclosed = std::mem::replace(form, empty);
        form.kind = Self::block(vec![TypedBodyItem::Expr(enclosed)]);
    }

    fn block(items: Vec<TypedBodyItem>) -> TypedExprKind {
        TypedExprKind::Control(TypedControl::Block(TypedBlock { items }))
    }
}

#[cfg(test)]
mod tests {
    use super::EnclosedForms;
    use crate::emit::test_program::TestProgram;
    use crate::emit::tree_position::TreePosition;
    use crate::types::{TypedControl, TypedExpr, TypedExprKind};

    struct EncloseFixture;

    impl EncloseFixture {
        const SOURCE: &'static str = "
            (defn pick (low high) (+ low high))
            (defn main () (local sum (pick 1 (pick 2 3))) (println sum))";

        fn enclosed_inner(expr: &TypedExpr) -> &TypedExpr {
            let TypedExprKind::Control(TypedControl::Block(block)) = &expr.kind else {
                panic!("the form is in a block");
            };
            block.tail().expect("the form ends the block")
        }
    }

    #[test]
    fn a_form_and_a_form_inside_it_are_each_enclosed_once() {
        let program = TestProgram::new(EncloseFixture::SOURCE);
        let sum = program.last_let_value("main");
        let path = program.path_to(sum, "(pick 2 3)");
        let mut forms = EnclosedForms::default();
        assert!(forms.are_empty());
        forms.add(TreePosition::along(&path[..1]));
        forms.add(TreePosition::along(&path));
        forms.add(TreePosition::along(&path));
        assert!(!forms.are_empty());
        let mut copy = sum.clone();
        forms.enclose_in(&mut copy);
        let outer = EncloseFixture::enclosed_inner(&copy);
        assert_eq!(program.text(outer), "(pick 1 (pick 2 3))");
        let children = outer.children();
        let inner = EncloseFixture::enclosed_inner(children.last().expect("an argument"));
        assert_eq!(program.text(inner), "(pick 2 3)");
        assert!(matches!(inner.kind, TypedExprKind::Call(..)));
    }
}
