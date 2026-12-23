use rustc_hash::FxHashMap;

use super::LiteralKinds;
use crate::types::ty::{Type, TypeVar};

pub(super) struct QueryLiterals<'c, C> {
    context: &'c C,
}

impl<'c, C: LiteralKinds> QueryLiterals<'c, C> {
    pub(super) fn new(context: &'c C) -> Self {
        Self { context }
    }

    pub(super) fn typed_as_in(&self, query: &Type, key: &Type) -> Type {
        query.substitute_vars(&self.number_types(query, key))
    }

    fn number_types(&self, query: &Type, key: &Type) -> FxHashMap<TypeVar, Type> {
        match query {
            Type::Var(var) if self.takes(*var, key) => [(*var, key.clone())].into_iter().collect(),
            _ if query.shares_head_with(key) => (query.parts().into_iter().zip(key.parts()))
                .flat_map(|(query, key)| self.number_types(query, key))
                .collect(),
            _ => FxHashMap::default(),
        }
    }

    fn takes(&self, literal: TypeVar, key: &Type) -> bool {
        let kind = self.context.literal_kind(literal);
        matches!((kind, key), (Some(kind), Type::Primitive(number)) if kind.accepts(*number))
    }
}
