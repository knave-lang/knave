use rustc_hash::FxHashSet;

use super::generalizable_variables::GeneralizableVariables;
use super::generalization::Generalization;
use super::generalization_rules::GeneralizationRules;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::entry_success::EntrySuccess;
use crate::types::pinnable_variables::PinnableVariables;
use crate::types::ty::{Type, TypeVar};
use crate::types::type_variables::TypeVariables;
use crate::types::variable_linking::VariableLinking;

pub(in crate::types) trait GeneralizationContext {
    fn is_entry(&self, binding: BindingId) -> bool;
    fn monomorphic_types(&self) -> &[Type];
    fn type_variables(&self) -> TypeVariables<'_>;
    fn generalizable_variables(&self) -> GeneralizableVariables<'_>;
    fn pinnable_variables(&self) -> PinnableVariables<'_>;
    fn generalization_rules(&self, pinnable: FxHashSet<TypeVar>) -> GeneralizationRules;
    fn variable_linking(&mut self) -> VariableLinking<'_>;
    fn entry_success(&mut self) -> EntrySuccess<'_>;
    fn generalization(&mut self, span: Span) -> Generalization<'_>;
}
