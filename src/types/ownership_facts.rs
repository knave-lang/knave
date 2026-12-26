mod returned_temporaries;

use rustc_hash::{FxHashMap, FxHashSet};

use super::field_copies::FieldCopies;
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
    pub mutable_function_bindings: FxHashSet<BindingId>,
    pub reach: ProgramReach,
    pub regions: Regions,
    pub single_instantiations: SingleInstantiations,
    pub field_copies: FieldCopies,
    pub stored_lenders: StoredLenders,
    pub returned_temporaries: ReturnedTemporaryBorrows,
}

#[derive(Default)]
pub struct LambdaFacts {
    pub escaping: FxHashSet<BindingId>,
    pub borrowing: FxHashMap<BindingId, FxHashSet<BindingId>>,
}
