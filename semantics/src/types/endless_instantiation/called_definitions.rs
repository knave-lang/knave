use super::{Implementations, RunParameters};
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct CalledDefinitions<'w, 'p> {
    implementations: &'p Implementations<'p>,
    bodies: &'w mut dyn RunParameters<'p>,
}

impl<'w, 'p> CalledDefinitions<'w, 'p> {
    pub(super) fn new(
        implementations: &'p Implementations<'p>,
        bodies: &'w mut dyn RunParameters<'p>,
    ) -> Self {
        Self {
            implementations,
            bodies,
        }
    }

    pub(super) fn surely_run(&mut self, callee: &TypedExpr, position: usize) -> bool {
        let TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) = &callee.kind else {
            return false;
        };
        let definition = self.implementations.definition(*binding);
        definition.is_some_and(|definition| self.bodies.surely_runs(definition, position))
    }
}
