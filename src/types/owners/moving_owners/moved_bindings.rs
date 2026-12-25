use crate::core::BindingId;
use crate::types::typed::{TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct MovedBindings<'p> {
    function: &'p TypedDefinition,
}

impl<'p> MovedBindings<'p> {
    pub(super) fn in_function(function: &'p TypedDefinition) -> Self {
        Self { function }
    }

    pub(super) fn behind_aliases(&self, moved: BindingId) -> Vec<BindingId> {
        (self.behind_closures(moved).into_iter())
            .flat_map(|binding| match self.aliased_by(binding) {
                Some(aliased) => self.behind_aliases(aliased),
                None => vec![binding],
            })
            .collect()
    }

    pub(super) fn behind_closures(&self, moved: BindingId) -> Vec<BindingId> {
        let captures = (self.value_of(moved))
            .and_then(TypedExpr::lambda_value)
            .map(|lambda| lambda.facts.moved_capture_bindings());
        match captures {
            Some(captures) => (captures.into_iter())
                .flat_map(|captured| self.behind_closures(captured))
                .collect(),
            None => vec![moved],
        }
    }

    fn aliased_by(&self, alias: BindingId) -> Option<BindingId> {
        match self.value_of(alias)?.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(aliased)) => Some(aliased),
            _ => None,
        }
    }

    fn value_of(&self, binding: BindingId) -> Option<&'p TypedExpr> {
        (self.function.value.let_bindings())
            .find(|(binder, _)| binder.binding == binding)
            .map(|(_, value)| value)
    }
}
