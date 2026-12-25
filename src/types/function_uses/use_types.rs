use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::literal_generics::LiteralGenerics;
use crate::types::scheme_match::SchemeMatch;
use crate::types::ty::{GenericId, Type};

pub(in crate::types) struct UseTypes {
    given: Vec<(GenericId, Option<Type>)>,
    through_caller: Box<[(GenericId, Rc<[Type]>)]>,
    matched: bool,
}

impl UseTypes {
    pub(in crate::types) fn of(params: &[GenericId], scheme: &Type, actual: &Type) -> Self {
        let mut bound = FxHashMap::default();
        let matched = SchemeMatch::bind(scheme, actual, &mut bound);
        let given = (params.iter())
            .map(|param| (*param, bound.remove(param)))
            .collect();
        Self {
            given,
            through_caller: Box::default(),
            matched,
        }
    }

    pub(in crate::types) fn traced_through_caller(
        mut self,
        literals: &LiteralGenerics,
        open_types: impl Fn(&Type) -> Option<Rc<[Type]>>,
    ) -> Self {
        self.through_caller = (self.given_to_each(literals))
            .filter_map(|(literal, ty)| Some((literal, open_types(ty?)?)))
            .collect();
        self
    }

    fn given_to_each(
        &self,
        literals: &LiteralGenerics,
    ) -> impl Iterator<Item = (GenericId, Option<&Type>)> {
        (self.given.iter())
            .filter(|(param, _)| literals.contains(*param))
            .map(|(param, ty)| (*param, ty.as_ref()))
    }

    pub(in crate::types) fn decided(&self, generic: GenericId) -> Option<&[Type]> {
        self.traced(generic)
            .filter(|types| self.matched && types.iter().all(Type::is_concrete))
    }

    pub(in crate::types) fn traced(&self, generic: GenericId) -> Option<&[Type]> {
        let through_caller = (self.through_caller.iter()).find(|(literal, _)| *literal == generic);
        match through_caller {
            Some((_, types)) => Some(types),
            None => self.given_to(generic).map(std::slice::from_ref),
        }
    }

    pub(in crate::types) fn given_to(&self, generic: GenericId) -> Option<&Type> {
        (self.given.iter())
            .find(|(param, _)| *param == generic)
            .and_then(|(_, ty)| ty.as_ref())
    }
}
