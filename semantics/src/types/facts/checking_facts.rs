use crate::scope::Phase;
use crate::types::passing::VectorModes;
use crate::types::rust_types::{PreludeDefinitions, ProgramRustTypes};
use crate::types::signatures::{SelflessMethods, TraitArguments, WrittenParameters};

#[derive(Default)]
pub(in crate::types) struct CheckingFacts {
    pub(in crate::types) prelude_definitions: PreludeDefinitions,
    pub(in crate::types) program_rust_types: ProgramRustTypes,
    pub(in crate::types) written_parameters: WrittenParameters,
    pub(in crate::types) trait_arguments: TraitArguments,
    pub(in crate::types) selfless_methods: SelflessMethods,
    pub(in crate::types) vector_modes: VectorModes,
    pub(in crate::types) phase: Phase,
}
