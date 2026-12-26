use crate::ownership::OwnershipVerdict;
use crate::types::{InheritedRules, InstantiationReport, LearnedFacts, TypedProgram};

pub(super) struct CheckedProgram {
    pub(super) program: TypedProgram,
    pub(super) learned: LearnedFacts,
    pub(super) ownership: OwnershipVerdict,
    pub(super) instantiations: InstantiationReport,
    pub(super) inherited: InheritedRules,
}
