use rustc_hash::{FxHashMap, FxHashSet};

use super::copy::InferredCopies;
use super::field_copies::FieldCopies;
use super::passing::{ParameterModes, StoredLenders};
use super::program_reach::ProgramReach;
use super::regions::Regions;
use super::single_instantiations::SingleInstantiations;
use crate::core::BindingId;

#[derive(Default)]
pub struct OwnershipFacts {
    pub parameter_modes: ParameterModes,
    pub stored_function_parameters: FxHashSet<BindingId>,
    pub borrowing_lambdas: FxHashMap<BindingId, FxHashSet<BindingId>>,
    pub mutable_function_bindings: FxHashSet<BindingId>,
    pub reach: ProgramReach,
    pub regions: Regions,
    pub single_instantiations: SingleInstantiations,
    pub changed_copies: InferredCopies,
    pub field_copies: FieldCopies,
    pub stored_lenders: StoredLenders,
}
