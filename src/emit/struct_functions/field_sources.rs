use super::field_source::FieldSource;
use crate::core::BindingId;
use crate::emit::plan::EmitPlan;
use crate::emit::template::Template;
use crate::emit::written_values::{FunctionSource, FunctionSources};
use crate::types::{Type, TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Clone, Copy)]
pub(super) struct FieldSources<'a> {
    plan: &'a EmitPlan<'a>,
    functions: FunctionSources<'a>,
}

impl<'a> FieldSources<'a> {
    pub(super) fn new(plan: &'a EmitPlan<'a>) -> Self {
        Self {
            plan,
            functions: FunctionSources::new(plan),
        }
    }

    pub(super) fn written_at(&self, value: &TypedExpr) -> Option<FieldSource> {
        if Self::returns_a_function(&value.ty) {
            return None;
        }
        (self.functions.written_at(value).map(FieldSource::Function))
            .or_else(|| self.template_at(value))
    }

    fn returns_a_function(ty: &Type) -> bool {
        matches!(ty, Type::Function(_, _, result) if result.holds_function())
    }

    fn template_at(&self, value: &TypedExpr) -> Option<FieldSource> {
        match value.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(template, _))
                if self.plan.item(template).is_none() =>
            {
                Some(self.of_template(template, value))
            }
            _ => None,
        }
    }

    fn of_template(&self, template: BindingId, value: &TypedExpr) -> FieldSource {
        if self.is_emitted_as_closure(template) {
            FieldSource::TemplateClosure(value)
        } else {
            FieldSource::Function(FunctionSource::Named(template))
        }
    }

    fn is_emitted_as_closure(&self, template: BindingId) -> bool {
        let value = (self.plan.definitions().definition(template)).map(|found| &found.value.kind);
        matches!(value, Some(TypedExprKind::Leaf(TypedLeaf::Rust(template)))
            if !Template::new(&template.template).is_path())
    }
}
