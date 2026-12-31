use rustc_hash::FxHashMap;

use super::use_collection::UseCollection;
use crate::core::BindingId;
use crate::expand::Program;
use crate::types::function_uses::{CollectedFunction, CollectedUse, OwnTypes, TypeOrigins};
use crate::types::graph::DefinitionGraph;
use crate::types::instantiation_target::InstantiationTarget;
use crate::types::typed::TypedProgram;
use crate::types::written_signatures::WrittenSignatures;

pub struct OriginSearch<'t> {
    graph: &'t DefinitionGraph<'t>,
    typed: &'t TypedProgram,
    targets: FxHashMap<BindingId, InstantiationTarget>,
}

impl<'t> OriginSearch<'t> {
    pub fn new(program: &Program, graph: &'t DefinitionGraph<'t>, typed: &'t TypedProgram) -> Self {
        Self {
            graph,
            typed,
            targets: InstantiationTarget::all_of(typed, &WrittenSignatures::of(program)),
        }
    }

    pub(in crate::types) fn origins(&self) -> TypeOrigins<'t> {
        let groups = self.graph.component_indexes();
        let (uses, _) = UseCollection::new(self.typed, &self.targets, &groups).collected();
        let mut origins = TypeOrigins::new(OwnTypes::new(self.typed));
        for component in self.graph.components().iter().rev() {
            let group: Vec<CollectedFunction<'_>> = (component.iter())
                .filter_map(|function| self.collected(*function, &uses))
                .collect();
            origins.record(&group);
        }
        origins
    }

    fn collected<'c>(
        &'c self,
        function: BindingId,
        uses: &'c FxHashMap<BindingId, Vec<CollectedUse<'c>>>,
    ) -> Option<CollectedFunction<'c>> {
        Some(CollectedFunction {
            function,
            target: self.targets.get(&function)?,
            uses: uses.get(&function).map_or(&[], Vec::as_slice),
        })
    }
}
