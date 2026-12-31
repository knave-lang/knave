use rustc_hash::FxHashSet;

use super::lambda_facts::LambdaFacts;
use super::single_instantiations::SingleInstantiations;
use crate::core::BindingId;
use crate::types::constants::ConstantIntegers;
use crate::types::field_copies::FieldCopies;
use crate::types::passing::{LastingLenders, ParameterModes};
use crate::types::program::ProgramReach;
use crate::types::regions::{Regions, TraitMethodLifetimes};

#[derive(Default)]
pub struct OwnershipFacts {
    pub parameter_modes: ParameterModes,
    pub stored_function_parameters: FxHashSet<BindingId>,
    pub lambdas: LambdaFacts,
    pub reach: ProgramReach,
    pub regions: Regions,
    pub method_lifetimes: TraitMethodLifetimes,
    pub single_instantiations: SingleInstantiations,
    pub constants: ConstantIntegers,
    pub field_copies: FieldCopies,
    pub lasting_lenders: LastingLenders,
}
