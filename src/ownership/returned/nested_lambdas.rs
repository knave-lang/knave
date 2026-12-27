use crate::ownership::parameter_owner::ParameterOwner;
use crate::types::{TypedExpr, TypedExprKind, TypedLambda};

pub struct NestedLambdas<'e> {
    parent: &'e TypedExpr,
}

impl<'e> NestedLambdas<'e> {
    pub fn inside(parent: &'e TypedExpr) -> Self {
        Self { parent }
    }

    pub fn with_owners(&self) -> Vec<(&'e TypedLambda, ParameterOwner)> {
        self.parent
            .children()
            .into_iter()
            .flat_map(|child| self.from_child(child))
            .collect()
    }

    fn from_child(&self, child: &'e TypedExpr) -> Vec<(&'e TypedLambda, ParameterOwner)> {
        let nested = NestedLambdas::inside(child).with_owners();
        match &child.kind {
            TypedExprKind::Fn(lambda) => {
                let own = (lambda.as_ref(), self.owner_of(child));
                std::iter::once(own).chain(nested).collect()
            }
            _ => nested,
        }
    }

    fn owner_of(&self, lambda: &TypedExpr) -> ParameterOwner {
        match &self.parent.kind {
            TypedExprKind::Call(callee, _) if std::ptr::eq(callee.as_ref(), lambda) => {
                ParameterOwner::Loop
            }
            _ => ParameterOwner::Closure,
        }
    }
}
