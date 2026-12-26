use crate::core::{BindingId, FieldLabel};
use crate::types::typed::{
    TypedBodyItem, TypedDefinition, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
    TypedStructExpr,
};

pub struct StoringConstructor<'p> {
    lambda: &'p TypedLambda,
    owner: BindingId,
    built: &'p TypedExpr,
    stored: Vec<(&'p FieldLabel, BindingId)>,
}

impl<'p> StoringConstructor<'p> {
    pub fn of(definition: &'p TypedDefinition) -> Option<Self> {
        let lambda = definition.value.lambda_value()?;
        let [TypedBodyItem::Expr(built)] = lambda.body.items.as_slice() else {
            return None;
        };
        let TypedExprKind::Struct(TypedStructExpr::New(owner, fields)) = &built.kind else {
            return None;
        };
        let stored = (fields.iter())
            .map(|(label, value)| Some((label, Self::stored_local(value)?)))
            .collect::<Option<_>>()?;
        Some(Self {
            lambda,
            owner: *owner,
            built,
            stored,
        })
    }

    pub fn stored_local(value: &TypedExpr) -> Option<BindingId> {
        match value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(parameter)) => Some(parameter),
            _ => None,
        }
    }

    pub fn owner(&self) -> BindingId {
        self.owner
    }

    pub fn lambda(&self) -> &'p TypedLambda {
        self.lambda
    }

    pub fn built(&self) -> &'p TypedExpr {
        self.built
    }

    pub fn stored(&self) -> &[(&'p FieldLabel, BindingId)] {
        &self.stored
    }

    pub fn stored_positions(&self) -> impl Iterator<Item = (&'p FieldLabel, usize)> {
        (self.stored.iter()).filter_map(|(label, stored)| {
            let mut parameters = self.lambda.params.iter();
            Some((
                *label,
                parameters.position(|parameter| parameter.binding == *stored)?,
            ))
        })
    }
}
