use crate::core::BindingId;
use crate::emit::item_kind::ItemKind;
use crate::emit::plan::EmitPlan;
use crate::emit::template::Template;
use crate::ownership::Subtree;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum FieldSource {
    Named(BindingId),
    Closure(*const TypedExpr),
    ArrayOfSeveral,
}

#[derive(Clone, Copy)]
pub(super) struct FieldSources<'a> {
    plan: &'a EmitPlan<'a>,
}

impl<'a> FieldSources<'a> {
    pub(super) fn new(plan: &'a EmitPlan<'a>) -> Self {
        Self { plan }
    }

    pub(super) fn written_at(&self, value: &TypedExpr) -> Option<FieldSource> {
        match value.kind {
            _ if Self::returns_a_function(&value.ty) => None,
            TypedExprKind::Leaf(TypedLeaf::Global(function, _)) => self.of_global(function, value),
            TypedExprKind::Fn(_) if Subtree::first_capture(value).is_none() => {
                Some(FieldSource::Closure(value))
            }
            _ => None,
        }
    }

    fn returns_a_function(ty: &Type) -> bool {
        matches!(ty, Type::Function(_, _, result) if result.holds_function())
    }

    fn of_global(&self, function: BindingId, value: &TypedExpr) -> Option<FieldSource> {
        match self.plan.item(function).map(|item| item.kind) {
            Some(ItemKind::Function) => Some(FieldSource::Named(function)),
            Some(_) => None,
            None if self.is_emitted_as_closure(function) => Some(FieldSource::Closure(value)),
            None => Some(FieldSource::Named(function)),
        }
    }

    fn is_emitted_as_closure(&self, function: BindingId) -> bool {
        let value = self
            .plan
            .definition(function)
            .map(|found| &found.value.kind);
        matches!(value, Some(TypedExprKind::Leaf(TypedLeaf::Rust(template)))
            if !Template::new(&template.template).is_path())
    }
}
