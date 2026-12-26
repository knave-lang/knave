use rustc_hash::FxHashMap;

use super::function_value::{FunctionParts, FunctionValue};
use crate::core::BindingId;
use crate::types::{GenericBinding, TemplateBorrows, Type, TypedExpr, TypedExprKind};

pub(super) struct FunctionValues<'a> {
    function_params: &'a FxHashMap<BindingId, Vec<Type>>,
    templates: &'a TemplateBorrows,
}

impl<'a> FunctionValues<'a> {
    pub(super) fn new(
        function_params: &'a FxHashMap<BindingId, Vec<Type>>,
        templates: &'a TemplateBorrows,
    ) -> Self {
        Self {
            function_params,
            templates,
        }
    }

    pub(super) fn recognize(&self, value: &TypedExpr) -> Option<FunctionValue> {
        let named = value.function_value()?;
        let binding = named.binding;
        let Type::Function(_, used, result) = named.ty else {
            return None;
        };
        if self.is_template(value) {
            return Some(FunctionValue::Template(FunctionParts {
                binding,
                selected: named.selected,
                parameters: used.clone(),
                result: result.as_ref().clone(),
            }));
        }
        Some(FunctionValue::Named(FunctionParts {
            binding,
            selected: named.selected,
            parameters: self.used_params(binding, used)?,
            result: result.as_ref().clone(),
        }))
    }

    fn is_template(&self, value: &TypedExpr) -> bool {
        let callee = match &value.kind {
            TypedExprKind::Fn(lambda) => lambda.wrapped_call().map(|(callee, _)| callee),
            _ => Some(value),
        };
        callee.is_some_and(|callee| self.templates.is_template(callee))
    }

    pub(super) fn declared_params(&self, binding: BindingId) -> Option<&[Type]> {
        self.function_params.get(&binding).map(Vec::as_slice)
    }

    pub(super) fn used_params(&self, binding: BindingId, used: &[Type]) -> Option<Vec<Type>> {
        let declared = self.function_params.get(&binding)?;
        Some(GenericBinding::of_each(declared, used).substitute(declared))
    }
}
