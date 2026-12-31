#[cfg(test)]
mod collected_program_fixture;
mod trait_arguments;
mod unsized_argument_problems;
mod unsized_arguments;
mod written_parameters;
mod written_type_facts;
#[cfg(test)]
mod written_type_fixture;
mod written_type_lowering;
mod written_type_owners;
mod written_type_records;
mod written_type_variables;

#[cfg(test)]
pub(in crate::types) use collected_program_fixture::CollectedProgramFixture;
pub(in crate::types) use trait_arguments::TraitArguments;
pub(in crate::types) use unsized_arguments::UnsizedArguments;
pub(in crate::types) use written_parameters::{
    WrittenExtent, WrittenParameter, WrittenParameters, WrittenParts,
};
pub(in crate::types) use written_type_facts::WrittenTypeFacts;
#[cfg(test)]
pub(in crate::types) use written_type_fixture::WrittenTypeFixture;
pub(in crate::types) use written_type_lowering::WrittenTypeLowering;
pub(in crate::types) use written_type_owners::WrittenTypeOwners;
pub(in crate::types) use written_type_records::WrittenTypeRecords;
pub(super) use written_type_variables::WrittenTypeVariables;
