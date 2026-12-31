use super::collected_facts::CollectedFacts;
use crate::core::BindingId;
use crate::types::passing::VectorParameters;
use crate::types::typed::TypedDefinition;
use crate::types::unification::Unifier;

pub(in crate::types) struct GroupRecording<'a> {
    collected: &'a mut CollectedFacts,
    vectors: VectorParameters<'a>,
    unifier: &'a Unifier,
}

impl<'a> GroupRecording<'a> {
    pub(in crate::types) fn new(
        collected: &'a mut CollectedFacts,
        vectors: VectorParameters<'a>,
        unifier: &'a Unifier,
    ) -> Self {
        Self {
            collected,
            vectors,
            unifier,
        }
    }

    pub(in crate::types) fn record(&mut self, group: &[(BindingId, TypedDefinition)]) {
        let definitions = group.iter().map(|(_, definition)| definition);
        for definition in definitions.clone() {
            (self.collected.body_held_types).record(definition, self.unifier);
        }
        let vector_modes = &mut self.collected.checking_facts.vector_modes;
        vector_modes.record_group(definitions, &self.vectors);
    }
}
