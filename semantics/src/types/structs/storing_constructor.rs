use crate::core::{BindingId, FieldLabel};
use crate::types::typed::{
    TypedBodyItem, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedStructExpr,
};

pub struct StoringConstructor {
    owner: BindingId,
}

impl StoringConstructor {
    pub fn of(lambda: &TypedLambda) -> Option<Self> {
        let [TypedBodyItem::Expr(built)] = lambda.body.items.as_slice() else {
            return None;
        };
        let TypedExprKind::Struct(TypedStructExpr::New(owner, fields)) = &built.kind else {
            return None;
        };
        Self::stores_each_parameter_once(lambda, fields).then_some(Self { owner: *owner })
    }

    fn stores_each_parameter_once(
        lambda: &TypedLambda,
        fields: &[(FieldLabel, TypedExpr)],
    ) -> bool {
        let stored: Vec<Option<BindingId>> = (fields.iter())
            .map(|(_, value)| Self::stored_local(value))
            .collect();
        stored.len() == lambda.params.len()
            && (lambda.params.iter()).all(|param| stored.contains(&Some(param.binding)))
    }

    fn stored_local(value: &TypedExpr) -> Option<BindingId> {
        match value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => Some(local),
            _ => None,
        }
    }

    pub fn owner(&self) -> BindingId {
        self.owner
    }
}
