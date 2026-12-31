use super::plan::EmitPlan;
use crate::types::{
    SchemeBindings, Type, TypedBinder, TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf,
};

pub(super) struct GenericFunctionLocal<'a> {
    plan: &'a EmitPlan<'a>,
}

impl<'a> GenericFunctionLocal<'a> {
    pub(super) fn new(plan: &'a EmitPlan<'a>) -> Self {
        Self { plan }
    }

    pub(super) fn annotated(&self, binder: &TypedBinder, value: &TypedExpr) -> TypedBinder {
        TypedBinder {
            annotated: binder.annotated || self.needs_function_type(value),
            ..binder.clone()
        }
    }

    fn needs_function_type(&self, value: &TypedExpr) -> bool {
        match (&value.kind, value.ty.parameters()) {
            (TypedExprKind::Leaf(TypedLeaf::Global(function, _)), Some(parameters))
                if !parameters.iter().any(Type::holds_function) =>
            {
                self.plan
                    .definitions()
                    .definition(*function)
                    .is_some_and(|definition| {
                        Self::takes_borrowed_type_parameter(definition)
                            && Self::takes_unborrowed_types(definition, &value.ty)
                    })
            }
            _ => false,
        }
    }

    fn takes_borrowed_type_parameter(definition: &TypedDefinition) -> bool {
        let parameters = definition.scheme.body.parameters().unwrap_or_default();
        parameters.iter().any(Self::borrows_type_parameter)
    }

    fn borrows_type_parameter(parameter: &Type) -> bool {
        match parameter {
            Type::Ref(_, referent) => matches!(referent.innermost_referent(), Type::Generic(_)),
            _ => false,
        }
    }

    fn takes_unborrowed_types(definition: &TypedDefinition, instantiated: &Type) -> bool {
        let type_arguments = SchemeBindings::new(&definition.scheme).of(instantiated);
        type_arguments.iter().all(|(_, ty)| !ty.holds_reference())
    }
}
