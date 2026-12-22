use super::final_turbofish::FinalTurbofish;
use super::generic_positions::GenericPositions;
use super::plan::EmitPlan;
use crate::core::{RustTemplate, TypeExpr, TypeExprKind};
use crate::types::{GenericParam, Type, TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Clone, Copy)]
pub struct WrittenTypeCall<'p> {
    plan: &'p EmitPlan<'p>,
}

impl<'p> WrittenTypeCall<'p> {
    pub fn new(plan: &'p EmitPlan<'p>) -> Self {
        Self { plan }
    }

    pub fn with_fixed_type<'e>(&self, block: &'e TypedExpr) -> Option<&'e TypedExpr> {
        block.let_block_value().filter(|value| {
            block.holds_written_type()
                && !Self::is_coerced(value, &block.ty)
                && self.fixes_its_type(value)
        })
    }

    fn is_coerced(value: &TypedExpr, written: &Type) -> bool {
        value.ty.is_reference() && value.ty != *written
    }

    fn fixes_its_type(&self, value: &TypedExpr) -> bool {
        let TypedExprKind::Call(callee, _) = &value.kind else {
            return false;
        };
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding)) => self
                .plan
                .definition(*binding)
                .is_some_and(Self::fixes_its_result),
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                Self::has_concrete_result(&template.type_expr)
            }
            _ => false,
        }
    }

    fn has_concrete_result(template_type: &TypeExpr) -> bool {
        match GenericPositions::of_template(template_type) {
            Some(positions) => !positions.has_generic_result(),
            None => matches!(template_type.kind(), TypeExprKind::Function(..)),
        }
    }

    fn fixes_its_result(definition: &TypedDefinition) -> bool {
        let Type::Function(_, _, result) = &definition.scheme.body else {
            unreachable!("a called definition has a function type")
        };
        definition
            .scheme
            .params
            .iter()
            .filter(|parameter| result.mentions(parameter.id))
            .all(|parameter| Self::writes_type_argument(definition, parameter))
    }

    fn writes_type_argument(definition: &TypedDefinition, parameter: &GenericParam) -> bool {
        match &definition.value.kind {
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                Self::final_turbofish_names(template, parameter)
            }
            _ => false,
        }
    }

    fn final_turbofish_names(template: &RustTemplate, parameter: &GenericParam) -> bool {
        template.clauses.is_empty()
            && FinalTurbofish::of(&template.template)
                .is_some_and(|turbofish| turbofish.names(&parameter.name))
    }
}
