use crate::core::BindingId;
use crate::types::{ReturnedValues, TypedDefinition, TypedExpr, TypedExprKind, TypedProgram};

pub(in crate::ownership) struct MovedBindings<'p> {
    values: ReturnedValues<'p>,
    function: &'p TypedDefinition,
}

impl<'p> MovedBindings<'p> {
    pub(in crate::ownership) fn in_function(
        program: &'p TypedProgram,
        function: &'p TypedDefinition,
    ) -> Self {
        Self {
            values: ReturnedValues::new(program),
            function,
        }
    }

    pub(in crate::ownership) fn behind_value(&self, value: &TypedExpr) -> Vec<BindingId> {
        let moved = self
            .captured_by(value)
            .unwrap_or_else(|| value.place_root().into_iter().collect());
        self.behind_each(moved)
    }

    pub(in crate::ownership) fn behind_binding(&self, moved: BindingId) -> Vec<BindingId> {
        match self
            .value_of(moved)
            .and_then(|value| self.captured_by(value))
        {
            Some(captures) => self.behind_each(captures),
            None => vec![moved],
        }
    }

    fn behind_each(&self, captures: Vec<BindingId>) -> Vec<BindingId> {
        (captures.into_iter())
            .flat_map(|captured| self.behind_binding(captured))
            .collect()
    }

    fn captured_by(&self, value: &TypedExpr) -> Option<Vec<BindingId>> {
        let captures: Option<Vec<Vec<BindingId>>> = (self.values.of_value(value).into_iter())
            .map(|chosen| match &chosen.kind {
                TypedExprKind::Fn(lambda) => Some(lambda.facts.moved_capture_bindings()),
                _ => None,
            })
            .collect();
        Some(captures?.concat())
    }

    fn value_of(&self, binding: BindingId) -> Option<&'p TypedExpr> {
        (self.function.value.let_bindings())
            .find(|(binder, _)| binder.binding == binding)
            .map(|(_, value)| value)
    }
}
