use crate::core::{BindingId, FieldLabel};
use crate::types::typed::{
    TypedBodyItem, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedStructExpr,
};

pub struct StoringConstructor<'p> {
    owner: BindingId,
    fields: &'p [(FieldLabel, TypedExpr)],
}

impl<'p> StoringConstructor<'p> {
    pub fn of(lambda: &'p TypedLambda) -> Option<Self> {
        Self::building(lambda).filter(Self::stores_only_locals)
    }

    pub fn building(lambda: &'p TypedLambda) -> Option<Self> {
        let [TypedBodyItem::Expr(built)] = lambda.body.items.as_slice() else {
            return None;
        };
        let TypedExprKind::Struct(TypedStructExpr::New(owner, fields)) = &built.kind else {
            return None;
        };
        Some(Self {
            owner: *owner,
            fields,
        })
    }

    pub fn owner(&self) -> BindingId {
        self.owner
    }

    pub fn field_storing(&self, parameter: BindingId) -> Option<&'p FieldLabel> {
        (self.fields.iter())
            .find(|(_, value)| Self::stored_local(value) == Some(parameter))
            .map(|(label, _)| label)
    }

    fn stores_only_locals(&self) -> bool {
        (self.fields.iter()).all(|(_, value)| Self::stored_local(value).is_some())
    }

    fn stored_local(value: &TypedExpr) -> Option<BindingId> {
        match value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => Some(local),
            _ => None,
        }
    }
}
