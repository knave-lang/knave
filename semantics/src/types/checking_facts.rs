use super::prelude_definitions::PreludeDefinitions;
use super::program_rust_types::ProgramRustTypes;
use super::selfless_methods::SelflessMethods;
use super::trait_arguments::TraitArguments;
use super::vector_modes::VectorModes;
use super::written_parameters::WrittenParameters;
use crate::scope::Phase;

#[derive(Default)]
pub(super) struct CheckingFacts {
    pub(super) prelude_definitions: PreludeDefinitions,
    pub(super) program_rust_types: ProgramRustTypes,
    pub(super) written_parameters: WrittenParameters,
    pub(super) trait_arguments: TraitArguments,
    pub(super) selfless_methods: SelflessMethods,
    pub(super) vector_modes: VectorModes,
    pub(super) phase: Phase,
}

impl CheckingFacts {
    pub(super) fn checks_macro_code(&self) -> bool {
        self.phase == Phase::CompileTime
    }
}
