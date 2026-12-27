use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::ownership::owned_functions::OwnedFunctions;
use crate::types::{
    Type, TypedDefinition, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedModule,
    TypedProgram,
};

pub(in crate::ownership) struct OpaqueClosures {
    makers: FxHashSet<BindingId>,
    bindings: FxHashSet<BindingId>,
}

impl OpaqueClosures {
    pub(in crate::ownership) fn in_modules(
        program: &TypedProgram,
        modules: &[TypedModule],
        receivers: &FxHashSet<BindingId>,
    ) -> Self {
        let functions: Vec<_> = (modules.iter())
            .flat_map(|module| &module.definitions)
            .filter_map(|definition| Some((definition, definition.value.lambda_value()?)))
            .collect();
        let mut found = Self {
            makers: (functions.iter())
                .filter(|(definition, _)| Self::makes_a_closure(definition))
                .map(|(definition, _)| definition.binding)
                .collect(),
            bindings: FxHashSet::default(),
        };
        let owned = OwnedFunctions::except(&program.ownership.stored_function_parameters);
        for (definition, function) in functions {
            found.bindings.extend(owned.passed_to(function));
            if receivers.contains(&definition.binding) {
                found.collect_made_in(function);
            }
        }
        found
    }

    pub(in crate::ownership) fn into_bindings(self) -> FxHashSet<BindingId> {
        self.bindings
    }

    fn makes_a_closure(definition: &TypedDefinition) -> bool {
        matches!(&definition.scheme.body, Type::Function(_, _, result)
            if matches!(**result, Type::Function(..)))
    }

    fn collect_made_in(&mut self, function: &TypedLambda) {
        for (binder, value) in function.body.let_bindings() {
            if self.is_made(value) {
                self.bindings.insert(binder.binding);
            }
            if self.is_maker(value) {
                self.makers.insert(binder.binding);
            }
        }
    }

    fn is_made(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Call(callee, _) => self.is_maker(callee),
            TypedExprKind::Leaf(TypedLeaf::Local(closure)) => self.bindings.contains(closure),
            TypedExprKind::Control(control) => {
                (control.results().into_iter()).any(|result| self.is_made(result))
            }
            _ => false,
        }
    }

    fn is_maker(&self, function: &TypedExpr) -> bool {
        match &function.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(named, _) | TypedLeaf::Local(named)) => {
                self.makers.contains(named)
            }
            TypedExprKind::Fn(called) => called.body.tail().is_some_and(|tail| self.is_made(tail)),
            _ => false,
        }
    }
}
