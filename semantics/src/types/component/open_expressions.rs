use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::ty::TypeVar;
use crate::types::type_variables::TypeVariables;
use crate::types::typed::TypedExpr;

pub(super) struct OpenExpressions<'a> {
    variables: TypeVariables<'a>,
}

impl<'a> OpenExpressions<'a> {
    pub(super) fn new(variables: TypeVariables<'a>) -> Self {
        Self { variables }
    }

    pub(super) fn variables_in(&self, members: &[(BindingId, &TypedExpr)]) -> FxHashSet<TypeVar> {
        let mut open = FxHashSet::default();
        for (_, value) in members {
            self.collect(value, &mut open);
        }
        open
    }

    fn collect(&self, expr: &TypedExpr, open: &mut FxHashSet<TypeVar>) {
        let binders = expr.binders().into_iter().map(|binder| &binder.ty);
        open.extend(self.variables.free_in_order(binders.chain([&expr.ty])));
        for child in expr.children() {
            self.collect(child, open);
        }
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashSet;

    use super::OpenExpressions;
    use crate::types::generalization::GeneralizationFixture;
    use crate::types::typed::{TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind};
    use crate::types::{Type, TypeVar};

    struct BodyFixture {
        variables: GeneralizationFixture,
    }

    impl BodyFixture {
        fn new() -> Self {
            Self {
                variables: GeneralizationFixture::new(),
            }
        }

        fn block_of(child: TypedExpr) -> TypedExpr {
            let items = vec![TypedBodyItem::Expr(child)];
            TypedExpr {
                kind: TypedExprKind::Control(TypedControl::Block(TypedBlock { items })),
                ty: Type::unit(),
                span: GeneralizationFixture::span(),
            }
        }

        fn open_in(&self, expr: &TypedExpr) -> FxHashSet<TypeVar> {
            let members = [GeneralizationFixture::member(expr)];
            OpenExpressions::new(self.variables.variables()).variables_in(&members)
        }
    }

    #[test]
    fn an_expression_of_a_known_type_holds_no_open_variable() {
        let known = GeneralizationFixture::function(vec![Type::unit()], Type::unit());
        let fixture = BodyFixture::new();
        assert!(fixture.open_in(&BodyFixture::block_of(known)).is_empty());
    }

    #[test]
    fn a_variable_of_a_nested_expression_is_open() {
        let mut fixture = BodyFixture::new();
        let result = fixture.variables.var();
        let nested = GeneralizationFixture::function(Vec::new(), Type::Var(result));
        let open = fixture.open_in(&BodyFixture::block_of(nested));
        assert_eq!(open, FxHashSet::from_iter([result]));
    }

    #[test]
    fn a_variable_of_a_binder_is_open() {
        let mut fixture = BodyFixture::new();
        let parameter = fixture.variables.var();
        let mut function =
            GeneralizationFixture::function(vec![Type::Var(parameter)], Type::unit());
        function.ty = Type::unit();
        let open = fixture.open_in(&function);
        assert_eq!(open, FxHashSet::from_iter([parameter]));
    }
}
