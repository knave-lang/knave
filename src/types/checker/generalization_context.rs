use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::TypeChecker;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::entry_success::EntrySuccess;
use crate::types::generalization::{GeneralizableVariables, Generalization, GeneralizationRules};
use crate::types::generalization_context::GeneralizationContext;
use crate::types::literal_parameters::LiteralParameters;
use crate::types::pinnable_variables::PinnableVariables;
use crate::types::ty::{Type, TypeVar};
use crate::types::type_variables::TypeVariables;
use crate::types::variable_linking::VariableLinking;

impl GeneralizationContext for TypeChecker {
    fn is_entry(&self, binding: BindingId) -> bool {
        self.schemes.order.is_entry(binding)
    }

    fn monomorphic_types(&self) -> &[Type] {
        self.schemes.component.monomorphic()
    }

    fn type_variables(&self) -> TypeVariables<'_> {
        TypeChecker::type_variables(self)
    }

    fn generalizable_variables(&self) -> GeneralizableVariables<'_> {
        TypeChecker::generalizable_variables(self)
    }

    fn pinnable_variables(&self) -> PinnableVariables<'_> {
        TypeChecker::pinnable_variables(self)
    }

    fn generalization_rules(&self, pinnable: FxHashSet<TypeVar>) -> GeneralizationRules {
        let checked = self.schemes.order.recursive_group();
        let literal_parameters = if self.collected.copies.calls.copy_any(checked) {
            LiteralParameters::KeepReadsOpen
        } else {
            self.collected.literals.literal_parameters()
        };
        let inclusions = Rc::clone(self.declarations.traits().table.inclusions());
        GeneralizationRules::new(pinnable, literal_parameters, inclusions)
    }

    fn variable_linking(&mut self) -> VariableLinking<'_> {
        TypeChecker::variable_linking(self)
    }

    fn entry_success(&mut self) -> EntrySuccess<'_> {
        TypeChecker::entry_success(self)
    }

    fn generalization(&mut self, span: Span) -> Generalization<'_> {
        TypeChecker::generalization(self, span)
    }
}
