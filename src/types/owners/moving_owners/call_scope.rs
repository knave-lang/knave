use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::local_bindings::LocalBindings;
use super::value_part::ValuePart;
use crate::core::BindingId;
use crate::types::passing::PassedCall;
use crate::types::scheme_bindings::SchemeBindings;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::{TypedDefinition, TypedExpr, TypedLambda};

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
            SchemeBindings::new(function).by_generic(&self.in_reader_types(instantiated));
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

    fn in_reader_types(&self, ty: &Type) -> Type {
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

    pub(super) fn ty(&self) -> Type {
        self.scope.in_reader_types(&self.value.ty)
    }
}

impl<'p> ScopedClosure<'p> {
    pub(super) fn result_of(
        &self,
        call: &PassedCall<'p>,
        caller: &Rc<CallScope<'p>>,
    ) -> Option<ScopedValue<'p>> {
        let is_entered = |entered: &&TypedLambda| std::ptr::eq(*entered, self.lambda);
        if caller.entered.iter().any(is_entered) {
            return None;
        }
        let result = self.lambda.body.tail()?;
        Some(ScopedValue::whole(result, &self.entered_by(call, caller)))
    }

    fn entered_by(&self, call: &PassedCall<'p>, caller: &Rc<CallScope<'p>>) -> Rc<CallScope<'p>> {
        let mut arguments = self.scope.arguments.clone();
        for (param, argument) in self.lambda.params.iter().zip(call.arguments) {
            let argument = ScopedValue::whole(&argument.value, caller);
            arguments.insert(param.binding, argument);
        }
        let entered = caller.entered.iter().copied().chain([self.lambda]);
        Rc::new(CallScope {
            bindings: Rc::clone(&self.scope.bindings),
            generics: self.scope.generics.clone(),
            arguments,
            entered: entered.collect(),
        })
    }
}
