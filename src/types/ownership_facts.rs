mod returned_temporaries;

use rustc_hash::FxHashSet;

use super::constants::ConstantIntegers;
use super::field_copies::FieldCopies;
use super::lambda_facts::LambdaFacts;
use super::passing::{ParameterModes, StoredLenders};
use super::program_reach::ProgramReach;
use super::regions::Regions;
use super::single_instantiations::SingleInstantiations;
use crate::core::BindingId;

pub use returned_temporaries::ReturnedTemporaryBorrows;

#[derive(Default)]
pub struct OwnershipFacts {
    pub parameter_modes: ParameterModes,
    pub stored_function_parameters: FxHashSet<BindingId>,
    pub lambdas: LambdaFacts,
    pub reach: ProgramReach,
    pub regions: Regions,
    pub single_instantiations: SingleInstantiations,
    pub constants: ConstantIntegers,
    pub field_copies: FieldCopies,
    pub stored_lenders: StoredLenders,
    pub returned_temporaries: ReturnedTemporaryBorrows,
}
