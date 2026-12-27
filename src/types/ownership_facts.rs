use rustc_hash::{FxHashMap, FxHashSet};

use super::field_copies::FieldCopies;
use super::passing::{LastingLenders, ParameterModes};
use super::program_reach::ProgramReach;
use super::regions::Regions;
use super::single_instantiations::SingleInstantiations;
use crate::core::BindingId;

#[derive(Default)]
pub struct OwnershipFacts {
    pub parameter_modes: ParameterModes,
    pub stored_function_parameters: FxHashSet<BindingId>,
    pub escaping_lambdas: FxHashSet<BindingId>,
    pub borrowing_lambdas: FxHashMap<BindingId, FxHashSet<BindingId>>,
    pub mutable_function_bindings: FxHashSet<BindingId>,
    pub reach: ProgramReach,
    pub regions: Regions,
    pub single_instantiations: SingleInstantiations,
    pub field_copies: FieldCopies,
    pub lasting_lenders: LastingLenders,
}
