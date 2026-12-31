mod copy_only_unknowns;
mod open_unknowns;
mod shallow_resolution;
mod type_arguments;
mod type_coercions;
mod type_fitting;
mod type_unification;
mod unification_trials;
mod unknown_resolution;
#[allow(clippy::module_inception)]
mod unknowns;

pub(in crate::types) use copy_only_unknowns::CopyOnlyUnknowns;
pub(in crate::types) use open_unknowns::OpenUnknowns;
pub(in crate::types) use shallow_resolution::ShallowResolution;
pub(in crate::types) use type_arguments::TypeArguments;
pub(in crate::types) use type_coercions::TypeCoercions;
pub(in crate::types) use type_fitting::TypeFitting;
pub(in crate::types) use type_unification::TypeUnification;
pub(in crate::types) use unification_trials::UnificationTrials;
pub(in crate::types) use unknown_resolution::UnknownResolution;
pub(in crate::types) use unknowns::Unknowns;
