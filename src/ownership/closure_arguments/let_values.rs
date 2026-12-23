use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::types::{TypedBinder, TypedExpr, TypedLambda, TypedProgram};

pub struct LetValues<'p> {
    bindings: FxHashMap<BindingId, (&'p TypedBinder, &'p TypedExpr)>,
    named_parameters: FxHashSet<BindingId>,
}

impl<'p> LetValues<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        let bindings: FxHashMap<_, _> = program
            .modules
            .iter()
            .flat_map(|module| &module.definitions)
            .flat_map(|definition| definition.value.let_bindings())
            .map(|(binder, value)| (binder.binding, (binder, value)))
            .collect();
        let named_parameters = bindings
            .values()
            .filter_map(|(_, value)| value.lambda_value())
            .flat_map(|lambda| &lambda.params)
            .map(|parameter| parameter.binding)
            .collect();
        Self {
            bindings,
            named_parameters,
        }
    }

    pub fn value(&self, binding: BindingId) -> Option<&'p TypedExpr> {
        self.bindings.get(&binding).map(|(_, value)| *value)
    }

    pub fn names(&self, lambda: &TypedLambda) -> bool {
        lambda
            .params
            .first()
            .is_some_and(|parameter| self.named_parameters.contains(&parameter.binding))
    }

    pub fn unannotated(&self) -> impl Iterator<Item = &'p TypedExpr> + '_ {
        self.bindings
            .values()
            .filter(|(binder, _)| !binder.annotated)
            .map(|(_, value)| *value)
    }
}
