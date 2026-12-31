mod occurs_check;
mod peeling;
mod result_reopening;
mod text_erasure;
mod text_meet;
mod type_variables;
#[allow(clippy::module_inception)]
mod unification;
mod unification_trial;
mod unifier;
mod variable_linking;

pub(super) use peeling::ReferencePeeling;
#[cfg(test)]
use result_reopening::DefaultedResult;
pub(super) use result_reopening::ResultReopening;
pub(super) use type_variables::TypeVariables;
pub(super) use unification::Unification;
pub(super) use unification_trial::UnificationTrial;
pub(super) use unifier::{DeferredEquality, Unifier, UnifyError};
pub(super) use variable_linking::VariableLinking;
