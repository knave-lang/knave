use std::cell::OnceCell;

use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::ty::{Type, TypeVar};
use crate::types::typed::{TypedBinder, TypedExpr, TypedExprKind};
use crate::types::unification::Unifier;

pub(in crate::types) struct GeneralizedParameters<'m> {
    members: &'m [(BindingId, &'m TypedExpr)],
    variables: &'m [TypeVar],
    holders: OnceCell<FxHashMap<TypeVar, &'m TypedBinder>>,
}

impl<'m> GeneralizedParameters<'m> {
    pub(in crate::types) fn new(
        members: &'m [(BindingId, &'m TypedExpr)],
        variables: &'m [TypeVar],
    ) -> Self {
        Self {
            members,
            variables,
            holders: OnceCell::new(),
        }
    }

    pub(in crate::types) fn holding(
        &self,
        variable: TypeVar,
        unifier: &Unifier,
    ) -> Option<&'m TypedBinder> {
        let holders = self.holders.get_or_init(|| self.find_holders(unifier));
        holders.get(&variable).copied()
    }

    fn find_holders(&self, unifier: &Unifier) -> FxHashMap<TypeVar, &'m TypedBinder> {
        let binders: Vec<(&'m TypedBinder, Type)> = self
            .binders()
            .map(|binder| (binder, unifier.resolve(&binder.ty)))
            .collect();
        (self.variables.iter())
            .filter_map(|variable| {
                let open = Type::Var(*variable);
                let (holder, _) = binders.iter().find(|(_, ty)| ty.contains(&open))?;
                Some((*variable, *holder))
            })
            .collect()
    }

    fn binders(&self) -> impl Iterator<Item = &'m TypedBinder> {
        (self.members.iter())
            .filter_map(|(_, value)| match &value.kind {
                TypedExprKind::Fn(lambda) => Some(lambda.params.iter()),
                _ => None,
            })
            .flatten()
    }
}
