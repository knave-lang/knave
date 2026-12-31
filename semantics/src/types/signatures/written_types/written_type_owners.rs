use super::written_type_facts::WrittenTypeFacts;
use super::written_type_lowering::WrittenTypeLowering;
use super::written_type_records::WrittenTypeRecords;
use crate::core::BindingArena;
use crate::types::collected_facts::CollectedFacts;
use crate::types::declarations::{Declarations, GenericDeclarations};

pub(in crate::types) struct WrittenTypeOwners<'a> {
    pub(in crate::types) bindings: &'a BindingArena,
    pub(in crate::types) declarations: &'a Declarations,
    pub(in crate::types) collected: &'a CollectedFacts,
    pub(in crate::types) generics: GenericDeclarations<'a>,
    pub(in crate::types) records: WrittenTypeRecords<'a>,
}

impl<'a> WrittenTypeOwners<'a> {
    pub(in crate::types) fn into_parts(self) -> (WrittenTypeLowering<'a>, WrittenTypeFacts<'a>) {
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
