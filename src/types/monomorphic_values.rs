use super::dependency_graph::DependencyGraph;
use super::ty::Type;
use crate::core::BindingId;

#[derive(Default)]
pub(super) struct MonomorphicValues {
    values: Vec<(BindingId, Type)>,
}

impl MonomorphicValues {
    pub(super) fn push(&mut self, definition: BindingId, value: Type) {
        self.values.push((definition, value));
    }

    pub(super) fn types(&self) -> impl Iterator<Item = &Type> {
        self.values.iter().map(|(_, value)| value)
    }

    pub(super) fn shared_types(
        &self,
        dependencies: &DependencyGraph,
    ) -> impl Iterator<Item = &Type> {
        let shared =
            (self.values.iter()).filter(|(definition, _)| dependencies.is_shared(*definition));
        shared.map(|(_, value)| value)
    }
}
