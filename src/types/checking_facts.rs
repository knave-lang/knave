use super::alias_parameters::AliasParameters;
use super::prelude_definitions::PreludeDefinitions;
use super::selfless_methods::SelflessMethods;
use super::trait_arguments::TraitArguments;
use super::written_parameters::WrittenParameters;

#[derive(Default)]
pub(super) struct CheckingFacts {
    pub(super) prelude_definitions: PreludeDefinitions,
    pub(super) written_parameters: WrittenParameters,
    pub(super) trait_arguments: TraitArguments,
    pub(super) alias_parameters: AliasParameters,
    pub(super) selfless_methods: SelflessMethods,
}
