use rustc_hash::FxHashSet;

use super::entry_success::EntrySuccess;
use super::generalizable_variables::GeneralizableVariables;
use super::generalization::Generalization;
use super::generalization_rules::GeneralizationRules;
use super::pinnable_variables::PinnableVariables;
use super::ty::{Type, TypeVar};
use super::type_variables::TypeVariables;
use super::variable_linking::VariableLinking;
use crate::core::BindingId;
use crate::source::Span;

pub(super) trait GeneralizationContext {
    fn entry_function(&self) -> Option<BindingId>;
    fn monomorphic_types(&self) -> &[Type];
    fn type_variables(&self) -> TypeVariables<'_>;
    fn generalizable_variables(&self) -> GeneralizableVariables<'_>;
    fn pinnable_variables(&self) -> PinnableVariables<'_>;
    fn generalization_rules(&self, pinnable: FxHashSet<TypeVar>) -> GeneralizationRules;
    fn variable_linking(&mut self) -> VariableLinking<'_>;
    fn entry_success(&mut self) -> EntrySuccess<'_>;
    fn generalization(&mut self, span: Span) -> Generalization<'_>;
}
