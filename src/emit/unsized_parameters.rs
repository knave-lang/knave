use rustc_hash::FxHashSet;

use super::plan::EmitPlan;
use crate::core::{BindingId, PrimitiveType};
use crate::types::{
    Borrow, GenericBinding, GenericId, Type, TypedArgument, TypedDefinition, TypedExpr,
    TypedExprKind, TypedLeaf, TypedProgram,
};

pub struct UnsizedParameters {
    generic_ids: FxHashSet<GenericId>,
}

impl UnsizedParameters {
    pub fn of(program: &TypedProgram, plan: &EmitPlan<'_>) -> Self {
        let mut instances = Vec::new();
        for module in &program.modules {
            for definition in &module.definitions {
                if plan.item(definition.binding).is_none() {
                    continue;
                }
                Self::definition(plan, definition, &mut instances);
            }
        }
        Self {
            generic_ids: Self::solve(program, instances),
        }
    }

    pub fn contains(&self, generic: GenericId) -> bool {
        self.generic_ids.contains(&generic)
    }

    fn definition(
        plan: &EmitPlan<'_>,
        definition: &TypedDefinition,
        instances: &mut Vec<(GenericId, Type)>,
    ) {
        if matches!(definition.value.kind, TypedExprKind::Fn(_)) {
            Self::expr(plan, &definition.value, instances);
        }
    }

    fn expr(plan: &EmitPlan<'_>, expr: &TypedExpr, instances: &mut Vec<(GenericId, Type)>) {
        if let TypedExprKind::Leaf(TypedLeaf::Global(binding)) = &expr.kind {
            Self::instance(plan, *binding, &expr.ty, instances);
        }
        if let TypedExprKind::Call(callee, arguments) = &expr.kind
            && let TypedExprKind::Leaf(TypedLeaf::Global(binding)) = &callee.kind
            && Self::passes_a_reference_as_is(&callee.ty, arguments)
        {
            let emitted = Self::emitted_callee_type(&callee.ty, arguments);
            Self::instance(plan, *binding, &emitted, instances);
        }
        for child in expr.children() {
            Self::expr(plan, child, instances);
        }
    }

    fn instance(
        plan: &EmitPlan<'_>,
        binding: BindingId,
        actual: &Type,
        instances: &mut Vec<(GenericId, Type)>,
    ) {
        let Some(definition) = plan.definition(binding) else {
            return;
        };
        if !matches!(definition.value.kind, TypedExprKind::Fn(_)) {
            return;
        }
        instances.extend(GenericBinding::of(&definition.scheme.body, actual).into_bound());
    }

    fn emitted_callee_type(callee_type: &Type, arguments: &[TypedArgument]) -> Type {
        let Type::Function(kind, parameters, result) = callee_type else {
            return callee_type.clone();
        };
        let emitted = (parameters.iter().zip(arguments))
            .map(|(parameter, argument)| Self::emitted_parameter(parameter, argument))
            .collect();
        Type::Function(*kind, emitted, result.clone())
    }

    fn passes_a_reference_as_is(callee_type: &Type, arguments: &[TypedArgument]) -> bool {
        let parameters = callee_type.parameters().unwrap_or_default();
        (parameters.iter().zip(arguments))
            .any(|(parameter, argument)| Self::reference_passes_as_is(parameter, argument))
    }

    fn emitted_parameter(parameter: &Type, argument: &TypedArgument) -> Type {
        if Self::reference_passes_as_is(parameter, argument) {
            argument.value.ty.clone()
        } else {
            parameter.clone()
        }
    }

    fn reference_passes_as_is(parameter: &Type, argument: &TypedArgument) -> bool {
        let passed = &argument.value.ty;
        argument.borrow == Borrow::Shared
            && passed.is_reference()
            && matches!(parameter, Type::Ref(_, referent) if **referent == *passed)
    }

    fn solve(program: &TypedProgram, instances: Vec<(GenericId, Type)>) -> FxHashSet<GenericId> {
        let mut found = FxHashSet::default();
        loop {
            let mut changed = false;
            for (generic, actual) in &instances {
                if Self::is_unsized(program, actual, &found) && found.insert(*generic) {
                    changed = true;
                }
            }
            if !changed {
                return found;
            }
        }
    }

    fn is_unsized(program: &TypedProgram, ty: &Type, found: &FxHashSet<GenericId>) -> bool {
        match ty {
            Type::Primitive(PrimitiveType::Str) => true,
            Type::Named(binding, _) => program.declarations.types().rust_types().is_slice(*binding),
            Type::Generic(generic) => found.contains(generic),
            _ => false,
        }
    }
}
