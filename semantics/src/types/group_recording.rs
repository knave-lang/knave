use super::collected_facts::CollectedFacts;
use super::typed::TypedDefinition;
use super::unification::Unifier;
use super::vector_parameters::VectorParameters;
use crate::core::BindingId;

pub(super) struct GroupRecording<'a> {
    collected: &'a mut CollectedFacts,
    vectors: VectorParameters<'a>,
    unifier: &'a Unifier,
}

impl<'a> GroupRecording<'a> {
    pub(super) fn new(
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

    pub(super) fn record(&mut self, group: &[(BindingId, TypedDefinition)]) {
        let definitions = group.iter().map(|(_, definition)| definition);
        for definition in definitions.clone() {
            (self.collected.body_held_types).record(definition, self.unifier);
        }
        let vector_modes = &mut self.collected.checking_facts.vector_modes;
        vector_modes.record_group(definitions, &self.vectors);
    }
}
