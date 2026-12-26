use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::local_bindings::LocalBindings;
use super::value_part::ValuePart;
use crate::core::BindingId;
use crate::types::scheme_bindings::SchemeBindings;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::{TypedDefinition, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf};

pub(super) struct CallScope<'p> {
    bindings: Rc<LocalBindings<'p>>,
    generics: FxHashMap<GenericId, Type>,
    arguments: FxHashMap<BindingId, ScopedValue<'p>>,
    entered: Vec<&'p TypedLambda>,
}

#[derive(Clone)]
pub(super) struct ScopedValue<'p> {
    pub(super) value: &'p TypedExpr,
    pub(super) part: ValuePart,
    pub(super) scope: Rc<CallScope<'p>>,
}

#[derive(Clone)]
pub(super) struct ScopedClosure<'p> {
    value: &'p TypedExpr,
    pub(super) lambda: &'p TypedLambda,
    pub(super) scope: Rc<CallScope<'p>>,
}

impl<'p> CallScope<'p> {
    pub(super) fn of(function: &'p TypedDefinition) -> Rc<Self> {
        Rc::new(Self {
            bindings: Rc::new(LocalBindings::in_function(function)),
            generics: FxHashMap::default(),
            arguments: FxHashMap::default(),
            entered: Vec::new(),
        })
    }

    pub(super) fn of_called(
        self: &Rc<Self>,
        function: &'p TypedDefinition,
        instantiated: &Type,
    ) -> Rc<Self> {
        let generics =
            SchemeBindings::new(&function.scheme).by_generic(&self.in_reader_types(instantiated));
        Rc::new(Self {
            bindings: Rc::new(LocalBindings::in_function(function)),
            generics,
            arguments: FxHashMap::default(),
            entered: self.entered.clone(),
        })
    }

    pub(super) fn value_of(self: &Rc<Self>, binding: BindingId) -> Option<ScopedValue<'p>> {
        if let Some(argument) = self.arguments.get(&binding) {
            return Some(argument.clone());
        }
        let (value, part) = self.bindings.value_of(binding)?;
        Some(ScopedValue {
            value,
            part: part.clone(),
            scope: Rc::clone(self),
        })
    }

    pub(super) fn type_of(&self, binding: BindingId) -> Option<Type> {
        Some(self.in_reader_types(self.bindings.type_of(binding)?))
    }

    pub(super) fn result(self: &Rc<Self>) -> Option<ScopedValue<'p>> {
        let tail = self.entered.last()?.body.tail()?;
        Some(ScopedValue::whole(tail, self))
    }

    pub(super) fn is_same_call(&self, other: &Self) -> bool {
        self.is_in_the_function_of(other)
            && self.generics == other.generics
            && self.arguments == other.arguments
    }

    fn is_in_the_function_of(&self, other: &Self) -> bool {
        let functions = self.entered.last().zip(other.entered.last());
        functions.is_some_and(|(function, other)| std::ptr::eq(*function, *other))
    }

    pub(super) fn in_reader_types(&self, ty: &Type) -> Type {
        ty.substitute(&self.generics)
    }
}

impl<'p> ScopedValue<'p> {
    pub(super) fn whole(value: &'p TypedExpr, scope: &Rc<CallScope<'p>>) -> Self {
        Self {
            value,
            part: ValuePart::default(),
            scope: Rc::clone(scope),
        }
    }

    pub(super) fn with_part(&self, part: ValuePart) -> Self {
        Self {
            value: self.value,
            part,
            scope: Rc::clone(&self.scope),
        }
    }

    pub(super) fn bound_value(&self) -> Option<Self> {
        let TypedExprKind::Leaf(TypedLeaf::Local(binding)) = &self.value.kind else {
            return None;
        };
        let bound = self.scope.value_of(*binding)?;
        Some(bound.with_part(bound.part.of_part(&self.part)))
    }

    pub(super) fn within_a_holder(&self, holder: &'p TypedExpr) -> Self {
        let holder = Self::whole(holder, &self.scope);
        let (holding, held) = (holder.ty(), self.ty());
        let position = holding.parts().into_iter().position(|part| *part == held);
        let within = position.map_or_else(ValuePart::default, ValuePart::of_type_argument);
        holder.with_part(within.of_part(&self.part))
    }

    pub(super) fn may_hold_a_closure(&self) -> bool {
        self.ty().holds_function()
    }

    pub(super) fn is_a_function(&self) -> bool {
        matches!(self.ty(), Type::Function(..))
    }

    fn ty(&self) -> Type {
        self.scope.in_reader_types(&self.value.ty)
    }
}

impl PartialEq for ScopedValue<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.value, other.value)
            && self.part == other.part
            && Rc::ptr_eq(&self.scope, &other.scope)
    }
}

impl<'p> ScopedClosure<'p> {
    pub(super) fn written_as(value: &'p TypedExpr, scope: &Rc<CallScope<'p>>) -> Option<Self> {
        Some(Self {
            value,
            lambda: value.lambda_value()?,
            scope: Rc::clone(scope),
        })
    }

    pub(super) fn as_value(&self) -> ScopedValue<'p> {
        ScopedValue::whole(self.value, &self.scope)
    }

    pub(super) fn is_same(&self, other: &Self) -> bool {
        std::ptr::eq(self.lambda, other.lambda) && Rc::ptr_eq(&self.scope, &other.scope)
    }

    pub(super) fn called_with(
        &self,
        arguments: Vec<ScopedValue<'p>>,
        caller: &CallScope<'p>,
    ) -> Option<Rc<CallScope<'p>>> {
        let is_entered = |entered: &&TypedLambda| std::ptr::eq(*entered, self.lambda);
        if caller.entered.iter().any(is_entered) {
            return None;
        }
        let entered = caller.entered.iter().copied().chain([self.lambda]);
        Some(Rc::new(CallScope {
            bindings: Rc::clone(&self.scope.bindings),
            generics: self.scope.generics.clone(),
            arguments: self.bound_arguments(arguments),
            entered: entered.collect(),
        }))
    }

    fn bound_arguments(
        &self,
        arguments: Vec<ScopedValue<'p>>,
    ) -> FxHashMap<BindingId, ScopedValue<'p>> {
        let params = self.lambda.params.iter().map(|param| param.binding);
        let passed = (params.zip(arguments)).filter(|(_, argument)| argument.may_hold_a_closure());
        (self.scope.arguments.clone().into_iter())
            .chain(passed)
            .collect()
    }
}
