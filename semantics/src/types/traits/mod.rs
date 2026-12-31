mod candidate_answer;
mod derives;
mod generic_answer;
mod help;
mod impls;
mod lowered_rows;
mod open_answer;
mod projections;
mod relations;
mod rust_trait;
mod rust_trait_paths;
mod structural;
mod trait_boxing;
#[cfg(test)]
mod trait_fixture;
mod trait_method_info;
mod trait_methods;
#[allow(clippy::module_inception)]
mod traits;
mod user_trait;

pub use candidate_answer::CandidateAnswer;
pub use derives::InferableDerives;
pub(super) use derives::{
    DerivableTraits, DerivePass, DerivePassSources, DeriveRules, DerivesBuilder,
};
#[cfg(test)]
pub(super) use derives::{DeriveBlockers, DeriveCatalog};
pub use generic_answer::GenericAnswer;
#[cfg(test)]
use help::TraitHelpFixture;
pub(super) use help::{
    EnumTraitHelp, ExplanationSources, StructTraitHelp, TraitHelp, TraitHelpVisibility,
};
pub(super) use impls::{
    ImplAbsorption, ImplItem, ImplSearch, ImplSelector, ImplementationCheck,
    ImplementationCollector, ImplementationVerdict, ImplementorOverlap, SelfPlace,
};
pub use impls::{ImplPosition, ImplSelection};
pub use lowered_rows::LoweredRows;
pub use open_answer::OpenAnswer;
use projections::OpenType;
pub use projections::{AssociatedType, ProjectionTable};
pub(super) use projections::{
    AssociatedValueCheck, LoweredAssociatedValue, ProjectionCheck, ProjectionFacts,
    ProjectionsBuilder, WrittenProjection,
};
use relations::TraitRowsReach;
pub use relations::{CloneRules, CopyRules, InferredCopies};
pub(super) use relations::{
    ReachedDeclaration, ReachedTraits, TraitArguments, TraitClaimCheck, TraitInclusions, TraitReach,
};
pub use rust_trait::RustTrait;
pub(super) use rust_trait_paths::RustTraitPaths;
pub(super) use structural::{ImplBoundUse, StructuralTraitPass, StructuralUseRecords};
pub use structural::{StructuralTrait, StructuralUse, StructuralUses};
pub(super) use trait_boxing::TraitBoxing;
#[cfg(test)]
pub(super) use trait_fixture::TraitFixture;
pub use trait_method_info::TraitMethodInfo;
pub(super) use trait_methods::TraitMethods;
pub(super) use traits::TraitRows;
pub use traits::TraitTable;
pub(super) use user_trait::UserTrait;
