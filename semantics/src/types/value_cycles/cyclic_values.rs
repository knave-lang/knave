use rustc_hash::FxHashMap;

use super::{ValueCycle, ValueReads};
use crate::core::{BindingId, ExprKind, Leaf};
use crate::diagnostic::Diagnostics;
use crate::types::collection_capabilities::DeclaredNames;
use crate::types::program::{Definition, DefinitionGraph};

pub(in crate::types) struct CyclicValues {
    cycles: Vec<ValueCycle>,
}

impl CyclicValues {
    pub(in crate::types) fn of(graph: &DefinitionGraph) -> Self {
        let computed: FxHashMap<BindingId, &Definition> = graph
            .definitions()
            .iter()
            .filter(|definition| Self::is_computed(definition))
            .map(|definition| (definition.binding, definition))
            .collect();
        Self {
            cycles: graph
                .components()
                .iter()
                .map(|component| component.iter().filter_map(|binding| computed.get(binding)))
                .flat_map(|members| ValueReads::among(members.copied().collect()).cycles())
                .collect(),
        }
    }

    pub(in crate::types) fn members(&self) -> impl Iterator<Item = BindingId> + '_ {
        self.cycles.iter().flat_map(ValueCycle::members)
    }

    pub(in crate::types) fn problems(&self, names: &impl DeclaredNames) -> Diagnostics {
        self.cycles
            .iter()
            .map(|cycle| cycle.problem(names))
            .collect()
    }

    fn is_computed(definition: &Definition) -> bool {
        !matches!(
            definition.value.kind(),
            ExprKind::Fn(_) | ExprKind::Leaf(Leaf::Rust(_) | Leaf::Literal(_))
        )
    }
}
