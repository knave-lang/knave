use super::alias_parameters::AliasParameters;
use super::graph::Definition;
use super::ty::Type;
use super::unifier::Unifier;
use crate::core::{ClosureKind, ExprKind};

pub(super) struct UnwrittenShapes<'a> {
    alias_parameters: &'a AliasParameters,
    unifier: &'a mut Unifier,
}

impl<'a> UnwrittenShapes<'a> {
    pub(super) fn new(alias_parameters: &'a AliasParameters, unifier: &'a mut Unifier) -> Self {
        Self {
            alias_parameters,
            unifier,
        }
    }

    pub(super) fn shape_of(&mut self, definition: &Definition) -> Type {
        match self.parameter_count(definition) {
            Some(count) => self.function(count),
            None => self.unifier.fresh(),
        }
    }

    fn parameter_count(&self, definition: &Definition) -> Option<usize> {
        match definition.value.kind() {
            ExprKind::Fn(lambda) => Some(lambda.params.len()),
            _ => self.alias_parameters.count_of(definition.binding),
        }
    }

    fn function(&mut self, parameter_count: usize) -> Type {
        let parameters = (0..parameter_count).map(|_| self.unifier.fresh()).collect();
        Type::Function(ClosureKind::Fn, parameters, Box::new(self.unifier.fresh()))
    }
}
