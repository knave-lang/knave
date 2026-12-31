use rustc_hash::FxHashMap;

use crate::types::ty::{GenericId, GenericParam, Scheme, Type};

#[derive(Clone, Copy)]
pub(super) struct FormScheme<'s> {
    scheme: &'s Scheme,
}

impl<'s> FormScheme<'s> {
    pub(super) fn new(scheme: &'s Scheme) -> Self {
        Self { scheme }
    }

    pub(super) fn generics(self) -> FxHashMap<GenericId, GenericParam> {
        (self.scheme.params.iter())
            .map(|param| (param.id, param.clone()))
            .collect()
    }

    pub(super) fn parameter(self, position: usize) -> Option<&'s Type> {
        self.scheme.body.parameters()?.get(position)
    }

    pub(super) fn result(self) -> &'s Type {
        match &self.scheme.body {
            Type::Function(_, _, result) => result,
            value => value,
        }
    }
}
