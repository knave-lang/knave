use super::text_view_node::TextViewNode;
use crate::types::{Borrow, TextViewRow, TypedArgument};

#[derive(Clone, Debug)]
pub struct ArgumentView {
    position: usize,
    node: TextViewNode,
    borrow: Borrow,
}

impl ArgumentView {
    pub fn new(position: usize, row: &TextViewRow, borrow: Borrow) -> Self {
        Self {
            position,
            node: TextViewNode::new(row),
            borrow,
        }
    }

    pub fn is_at(&self, position: usize) -> bool {
        self.position == position
    }

    pub fn node(&self) -> &TextViewNode {
        &self.node
    }

    pub fn place(&self, arguments: &mut [TypedArgument]) {
        let argument = &mut arguments[self.position];
        argument.value = self.node.viewing(argument.value.clone());
        argument.borrow = self.borrow;
    }
}

#[cfg(test)]
mod tests {
    use super::ArgumentView;
    use crate::core::{BindingId, PrimitiveType};
    use crate::source::{SourceId, Span};
    use crate::typed_fixtures::TypedProgramFixture;
    use crate::types::{Borrow, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

    struct LentFixture {
        fixture: TypedProgramFixture,
    }

    impl LentFixture {
        fn new() -> Self {
            Self {
                fixture: TypedProgramFixture::new(
                    "(type tally (fn ((iterator (ref string))) int))
                     (defn tally (items) (count items))",
                ),
            }
        }

        fn iterator(&self) -> Type {
            match &self.fixture.definition_value("tally").ty {
                Type::Function(_, parameters, _) => parameters[0].clone(),
                _ => panic!("`tally` is a function"),
            }
        }

        fn borrow_at_view(&self, lent: &Type, argument: Type) -> Borrow {
            let rows = self.fixture.program().declarations.types().text_views();
            let row = rows.viewing(lent).expect("the prelude views the lent type");
            let mut arguments = vec![TypedArgument {
                value: Self::local(argument),
                borrow: Borrow::None,
            }];
            ArgumentView::new(0, row, Borrow::None).place(&mut arguments);
            match &arguments[0].value.kind {
                TypedExprKind::Call(_, lent) => lent[0].borrow,
                _ => panic!("the argument is wrapped in its view"),
            }
        }

        fn local(ty: Type) -> TypedExpr {
            TypedExpr {
                kind: TypedExprKind::Leaf(TypedLeaf::Local(BindingId::from_index(0))),
                ty,
                span: Span::new(SourceId::new(0), 0..0),
            }
        }
    }

    #[test]
    fn owned_text_passes_to_its_view_as_a_shared_borrow() {
        let text = Type::Primitive(PrimitiveType::String);
        let borrow = LentFixture::new().borrow_at_view(&Type::shared(text.clone()), text);
        assert_eq!(borrow, Borrow::Shared);
    }

    #[test]
    fn an_iterator_passes_to_the_view_that_consumes_it_without_a_borrow() {
        let fixture = LentFixture::new();
        let iterator = fixture.iterator();
        assert_eq!(
            fixture.borrow_at_view(&iterator, iterator.clone()),
            Borrow::None
        );
    }
}
