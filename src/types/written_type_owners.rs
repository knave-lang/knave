use super::collected_facts::CollectedFacts;
use super::declarations::{Declarations, GenericDeclarations};
use super::written_type_facts::WrittenTypeFacts;
use super::written_type_lowering::WrittenTypeLowering;
use super::written_type_records::WrittenTypeRecords;
use crate::core::BindingArena;

pub(super) struct WrittenTypeOwners<'a> {
    pub(super) bindings: &'a BindingArena,
    pub(super) declarations: &'a Declarations,
    pub(super) collected: &'a CollectedFacts,
    pub(super) generics: GenericDeclarations<'a>,
    pub(super) records: WrittenTypeRecords<'a>,
}

impl<'a> WrittenTypeOwners<'a> {
    pub(super) fn into_parts(self) -> (WrittenTypeLowering<'a>, WrittenTypeFacts<'a>) {
        let facts = WrittenTypeFacts {
            bindings: self.bindings,
            declarations: self.declarations,
            trait_arguments: &self.collected.checking_facts.trait_arguments,
            type_arities: &self.collected.type_arities,
        };
        let lowering = WrittenTypeLowering::new(facts, self.generics, self.records);
        (lowering, facts)
    }
}
