use rustc_hash::FxHashMap;

use super::{ValueCycle, ValueReads};
use crate::core::{BindingArena, BindingId, ExprKind, Leaf};
use crate::diagnostic::Diagnostics;
use crate::types::definition_outcomes::DefinitionOutcomes;
use crate::types::graph::{Definition, DefinitionGraph};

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

    pub(in crate::types) fn outcomes(&self, graph: &DefinitionGraph) -> DefinitionOutcomes {
        let mut outcomes = DefinitionOutcomes::new(graph.reach().unreached());
        outcomes.fail(self.cycles.iter().flat_map(ValueCycle::members));
        outcomes
    }

    pub(in crate::types) fn problems(&self, bindings: &BindingArena) -> Diagnostics {
        self.cycles
            .iter()
            .map(|cycle| cycle.problem(bindings))
            .collect()
    }

    fn is_computed(definition: &Definition) -> bool {
        !matches!(
            definition.value.kind(),
            ExprKind::Fn(_) | ExprKind::Leaf(Leaf::Rust(_) | Leaf::Literal(_))
        )
    }
}
