use super::constants::ConstantIntegers;
use super::copy::InferredCopies;
use super::field_copies::FieldCopies;
use super::lambda_facts::LambdaFacts;
use super::passing::{LastingLenders, ParameterModes};
use super::program_reach::ProgramReach;
use super::regions::{Regions, TraitMethodLifetimes};
use super::single_instantiations::SingleInstantiations;

#[derive(Default)]
pub struct OwnershipFacts {
    pub parameter_modes: ParameterModes,
    pub lambdas: LambdaFacts,
    pub reach: ProgramReach,
    pub regions: Regions,
    pub method_lifetimes: TraitMethodLifetimes,
    pub single_instantiations: SingleInstantiations,
    pub copied_beside_changes: InferredCopies,
    pub constants: ConstantIntegers,
    pub field_copies: FieldCopies,
    pub lasting_lenders: LastingLenders,
}
