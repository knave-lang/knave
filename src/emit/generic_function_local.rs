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

    pub(super) fn binder(&self, binder: &TypedBinder, value: &TypedExpr) -> TypedBinder {
        let binder = binder.with_written_type(value);
        TypedBinder {
            annotated: binder.annotated || self.holds_generic_function(value),
            ..binder
        }
    }

    fn holds_generic_function(&self, value: &TypedExpr) -> bool {
        match value.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function)) if Self::takes_values(&value.ty) => {
                self.plan.definition(function).is_some_and(|definition| {
                    Self::stops_coercion(definition)
                        && Self::takes_unborrowed_types(definition, &value.ty)
                })
            }
            _ => false,
        }
    }

    fn takes_values(function: &Type) -> bool {
        match function {
            Type::Function(_, parameters, _) => !parameters.iter().any(Type::holds_function),
            _ => false,
        }
    }

    fn stops_coercion(definition: &TypedDefinition) -> bool {
        match &definition.scheme.body {
            Type::Function(_, parameters, _) => parameters.iter().any(Self::borrows_type_parameter),
            _ => false,
        }
    }

    fn borrows_type_parameter(parameter: &Type) -> bool {
        match parameter {
            Type::Ref(_, referent) => referent.is_generic_behind_shared_references(),
            _ => false,
        }
    }

    fn takes_unborrowed_types(definition: &TypedDefinition, instantiated: &Type) -> bool {
        let type_arguments = SchemeBindings::new(definition).of(instantiated);
        type_arguments.iter().all(|(_, ty)| !ty.holds_reference())
    }
}
