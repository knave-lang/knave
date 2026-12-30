use crate::core::TypeExprKind;
use crate::emit::plan::EmitPlan;
use crate::types::{
    TypedArgument, TypedControl, TypedExpr, TypedExprKind, TypedLeaf, TypedStructExpr,
};

pub(in crate::emit) struct UntypedValues<'a> {
    plan: &'a EmitPlan<'a>,
}

impl<'a> UntypedValues<'a> {
    pub(in crate::emit) fn new(plan: &'a EmitPlan<'a>) -> Self {
        Self { plan }
    }

    pub(in crate::emit) fn include(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Variant(_, payloads, _) => self.include_each(payloads.iter()),
            TypedExprKind::Struct(TypedStructExpr::New(_, fields)) => {
                self.include_each(fields.iter().map(|(_, field)| field))
            }
            TypedExprKind::Leaf(leaf) => self.is_generic(leaf),
            TypedExprKind::Call(callee, arguments) => self.include_call(callee, arguments),
            TypedExprKind::Borrow(_, borrowed) => self.include(borrowed),
            TypedExprKind::Control(control) => self.include_result_of(control),
            _ => false,
        }
    }

    fn include_call(&self, callee: &TypedExpr, arguments: &[TypedArgument]) -> bool {
        let arguments = arguments.iter().map(|argument| &argument.value);
        self.include(callee) && self.include_each(arguments)
    }

    fn include_each<'e>(&self, mut parts: impl Iterator<Item = &'e TypedExpr>) -> bool {
        parts.all(|part| self.include(part))
    }

    fn include_result_of(&self, control: &TypedControl) -> bool {
        match control {
            TypedControl::Block(block) => self.include_tail(block.tail()),
            TypedControl::If(_, then, otherwise) => self.include(then) && self.include(otherwise),
            TypedControl::Match(matched) => {
                (matched.arms.iter()).all(|arm| self.include_tail(arm.body.tail()))
            }
        }
    }

    fn include_tail(&self, tail: Option<&TypedExpr>) -> bool {
        tail.is_some_and(|tail| self.include(tail))
    }

    fn is_generic(&self, leaf: &TypedLeaf) -> bool {
        match leaf {
            TypedLeaf::Rust(template) => {
                matches!(template.type_expr.kind(), TypeExprKind::Where(..))
            }
            TypedLeaf::Global(binding, _) => (self.plan.definition(*binding))
                .is_some_and(|definition| !definition.scheme.params.is_empty()),
            _ => false,
        }
    }
}
