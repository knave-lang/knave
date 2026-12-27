use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::declarations::TypeDeclarations;
use crate::types::ty::{Lifetime, Type};

#[derive(Clone, Copy)]
pub struct TypeBorrows<'a> {
    types: &'a TypeDeclarations,
}

impl<'a> TypeBorrows<'a> {
    pub fn new(types: &'a TypeDeclarations) -> Self {
        Self { types }
    }

    pub fn has_lifetime_parameter(&self, binding: BindingId) -> bool {
        self.has_lifetime_parameter_with(binding, &mut FxHashSet::default())
    }

    fn has_lifetime_parameter_with(
        &self,
        binding: BindingId,
        visiting: &mut FxHashSet<BindingId>,
    ) -> bool {
        if let Some(definition) = self.types.structs().get(binding) {
            return !definition.lifetimes.is_empty()
                || self.definition_holds_borrow_with(binding, visiting);
        }
        if let Some(definition) = self.types.enums().get(binding) {
            return definition.rust.is_none()
                && (!definition.lifetimes.is_empty()
                    || self.definition_holds_borrow_with(binding, visiting));
        }
        false
    }

    pub fn function_type_needs_shared_lifetime(&self, parameters: &[Type], result: &Type) -> bool {
        self.function_type_returns_borrow(result) && self.parameter_lifetimes(parameters) > 1
    }

    pub fn function_type_needs_outer_lifetime(&self, parameters: &[Type], result: &Type) -> bool {
        self.function_type_needs_outer_lifetime_with(parameters, result, &mut FxHashSet::default())
    }

    fn function_type_needs_outer_lifetime_with(
        &self,
        parameters: &[Type],
        result: &Type,
        visiting: &mut FxHashSet<BindingId>,
    ) -> bool {
        self.function_type_returns_borrow_with(result, visiting)
            && self.parameter_lifetimes_with(parameters, visiting) == 0
    }

    fn parameter_lifetimes(&self, parameters: &[Type]) -> usize {
        self.parameter_lifetimes_with(parameters, &mut FxHashSet::default())
    }

    fn parameter_lifetimes_with(
        &self,
        parameters: &[Type],
        visiting: &mut FxHashSet<BindingId>,
    ) -> usize {
        parameters
            .iter()
            .map(|parameter| self.borrow_lifetimes_with(parameter, visiting))
            .sum()
    }

    pub fn function_type_returns_borrow(&self, result: &Type) -> bool {
        self.function_type_returns_borrow_with(result, &mut FxHashSet::default())
    }

    fn function_type_returns_borrow_with(
        &self,
        result: &Type,
        visiting: &mut FxHashSet<BindingId>,
    ) -> bool {
        self.borrow_lifetimes_with(result, visiting) > 0
            || self.type_needs_outer_lifetime_with(result, visiting)
    }

    pub fn borrow_lifetimes(&self, ty: &Type) -> usize {
        self.borrow_lifetimes_with(ty, &mut FxHashSet::default())
    }

    fn borrow_lifetimes_with(&self, ty: &Type, visiting: &mut FxHashSet<BindingId>) -> usize {
        match ty {
            Type::Ref(lifetime, inner) | Type::Mut(lifetime, inner) => {
                usize::from(*lifetime == Lifetime::Elided)
                    + self.borrow_lifetimes_with(inner, visiting)
            }
            Type::Named(binding, arguments) => {
                usize::from(self.has_lifetime_parameter_with(*binding, visiting))
                    + arguments
                        .iter()
                        .map(|argument| self.borrow_lifetimes_with(argument, visiting))
                        .sum::<usize>()
            }
            Type::TraitObject(_) => 0,
            Type::Function(..) | Type::Var(_) | Type::Generic(_) | Type::Primitive(_) => 0,
        }
    }

    pub fn type_holds_borrow(&self, ty: &Type) -> bool {
        self.type_holds_borrow_with(ty, &mut FxHashSet::default())
    }

    fn type_holds_borrow_with(&self, ty: &Type, visiting: &mut FxHashSet<BindingId>) -> bool {
        match ty {
            Type::Ref(..) | Type::Mut(..) => true,
            Type::Function(_, parameters, result) => {
                self.function_type_needs_outer_lifetime_with(parameters, result, visiting)
            }
            Type::Named(binding, arguments) => {
                arguments
                    .iter()
                    .any(|argument| self.type_holds_borrow_with(argument, visiting))
                    || self.definition_holds_borrow_with(*binding, visiting)
            }
            Type::Var(_) | Type::Generic(_) | Type::Primitive(_) | Type::TraitObject(_) => false,
        }
    }

    fn definition_holds_borrow_with(
        &self,
        binding: BindingId,
        visiting: &mut FxHashSet<BindingId>,
    ) -> bool {
        if !visiting.insert(binding) {
            return false;
        }
        let holds = if let Some(definition) = self.types.structs().get(binding) {
            definition
                .fields
                .iter()
                .any(|(_, field)| self.type_holds_borrow_with(field, visiting))
        } else if let Some(definition) = self.types.enums().get(binding) {
            definition.rust.is_none()
                && definition
                    .payload_types()
                    .any(|payload| self.type_holds_borrow_with(payload, visiting))
        } else {
            false
        };
        visiting.remove(&binding);
        holds
    }

    fn type_needs_outer_lifetime_with(
        &self,
        ty: &Type,
        visiting: &mut FxHashSet<BindingId>,
    ) -> bool {
        match ty {
            Type::Function(_, parameters, result) => {
                self.function_type_needs_outer_lifetime_with(parameters, result, visiting)
            }
            Type::Named(_, arguments) => arguments
                .iter()
                .any(|argument| self.type_needs_outer_lifetime_with(argument, visiting)),
            Type::Ref(..)
            | Type::Mut(..)
            | Type::Var(_)
            | Type::Generic(_)
            | Type::Primitive(_)
            | Type::TraitObject(_) => false,
        }
    }
}
