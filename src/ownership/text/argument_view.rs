use std::rc::Rc;

use crate::core::{PrimitiveType, RustTemplate};
use crate::types::{Borrow, TextViewRow, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Clone, Debug)]
pub struct ArgumentView {
    position: usize,
    template: Rc<RustTemplate>,
    scheme: Type,
    view: Type,
    borrow: Borrow,
}

impl ArgumentView {
    pub fn new(position: usize, row: &TextViewRow, borrow: Borrow) -> Self {
        Self {
            position,
            template: Rc::clone(row.template()),
            scheme: row.scheme().clone(),
            view: row.view().clone(),
            borrow,
        }
    }

    pub fn template(&self) -> &Rc<RustTemplate> {
        &self.template
    }

    pub fn scheme(&self) -> &Type {
        &self.scheme
    }

    pub fn place(&self, arguments: &mut [TypedArgument]) {
        let argument = &mut arguments[self.position];
        let lent = argument.value.clone();
        let span = lent.span;
        let callee = TypedExpr {
            kind: TypedExprKind::Leaf(TypedLeaf::Rust(Rc::clone(&self.template))),
            ty: self.scheme.clone(),
            span,
        };
        let lent = TypedArgument {
            borrow: Self::lent_borrow(&lent),
            value: lent,
        };
        argument.value = TypedExpr {
            kind: TypedExprKind::Call(Box::new(callee), vec![lent]),
            ty: self.view.clone(),
            span,
        };
        argument.borrow = self.borrow;
    }

    fn lent_borrow(lent: &TypedExpr) -> Borrow {
        if lent.ty == Type::Primitive(PrimitiveType::String) {
            Borrow::Shared
        } else {
            Borrow::None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ArgumentView;
    use crate::core::{BindingId, PrimitiveType};
    use crate::source::{SourceId, Span};
    use crate::types::{
        Borrow, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf, TypedProgramFixture,
    };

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
