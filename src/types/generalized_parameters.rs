use super::ty::{Type, TypeVar};
use super::typed::{TypedBinder, TypedExpr, TypedExprKind};
use super::unifier::Unifier;
use crate::core::BindingId;

pub(super) struct GeneralizedParameters<'m> {
    binders: Vec<&'m TypedBinder>,
    variables: &'m [TypeVar],
}

impl<'m> GeneralizedParameters<'m> {
    pub(super) fn of(members: &[(BindingId, &'m TypedExpr)], variables: &'m [TypeVar]) -> Self {
        let binders = (members.iter())
            .filter_map(|(_, value)| match &value.kind {
                TypedExprKind::Fn(lambda) => Some(lambda.params.iter()),
                _ => None,
            })
            .flatten()
            .collect();
        Self { binders, variables }
    }

    pub(super) fn holding(&self, variable: TypeVar, unifier: &Unifier) -> Option<&'m TypedBinder> {
        if !self.variables.contains(&variable) {
            return None;
        }
        let open = Type::Var(variable);
        (self.binders.iter())
            .find(|binder| unifier.resolve(&binder.ty).contains(&open))
            .copied()
    }
}
