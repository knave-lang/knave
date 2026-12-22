use super::alias_parameters::AliasParameters;
use super::graph::Definition;
use super::ty::Type;
use super::unifier::Unifier;
use crate::core::{ClosureKind, ExprKind};

pub(super) struct UnwrittenShape {
    parameter_count: Option<usize>,
}

impl UnwrittenShape {
    pub(super) fn of(definition: &Definition, alias_parameters: &AliasParameters) -> Self {
        let parameter_count = match definition.value.kind() {
            ExprKind::Fn(lambda) => Some(lambda.params.len()),
            _ => alias_parameters.count_of(definition.binding),
        };
        Self { parameter_count }
    }

    pub(super) fn open(&self, unifier: &mut Unifier) -> Type {
        let Some(count) = self.parameter_count else {
            return unifier.fresh();
        };
        let parameters = (0..count).map(|_| unifier.fresh()).collect();
        Type::Function(ClosureKind::Fn, parameters, Box::new(unifier.fresh()))
    }
}
