use super::call_target::CallTarget;
use super::callee_scheme::CalleeScheme;
use super::inline_flows::InlineFlows;
use super::representation::Representation;
use super::slot_owner::SlotOwner;
use super::template_call::TemplateCall;
use super::text_position::TextPositions;
use super::text_program::site::Site;
use super::text_value::TextValue;
use super::walk_context::WalkContext;
use crate::core::{PrimitiveType, RustTemplate, TypeExpr, TypeExprKind};
use crate::source::Span;
use crate::types::{SyntheticTemplate, TypedExpr};

pub struct InlineRust<'t> {
    template: TemplateCall<'t>,
    queries: Vec<usize>,
    rust: &'t RustTemplate,
}

impl<'t> InlineRust<'t> {
    pub fn new((scheme, rust): (CalleeScheme<'t>, &'t RustTemplate), queries: Vec<usize>) -> Self {
        Self {
            template: TemplateCall::new(scheme),
            queries,
            rust,
        }
    }

    fn shares_nested_text(&self, call: &TypedExpr, values: &[TextValue]) -> bool {
        let gives_text = TextPositions::holds_text(&call.ty);
        let holds_nested_text = values.iter().any(|value| !value.nested().is_empty());
        let gives_nested_text =
            (TextPositions::of(&call.ty).iter()).any(|position| !position.path.is_top());
        (gives_text || !self.rust.has_written_type()) && (holds_nested_text || gives_nested_text)
    }

    fn refers_to_owned_text(written: &TypeExpr) -> bool {
        match written.kind() {
            TypeExprKind::Reference(_, _, inner) => Self::refers_to_owned_text(inner),
            TypeExprKind::Primitive(primitive) => *primitive == PrimitiveType::String,
            _ => false,
        }
    }
}

impl<'t> CallTarget<'t> for InlineRust<'t> {
    fn scheme(&self) -> &CalleeScheme<'t> {
        self.template.scheme()
    }

    fn inline_value(
        &self,
        context: &mut WalkContext<'_, '_>,
        call: &TypedExpr,
        values: &[TextValue],
    ) -> Option<TextValue> {
        if !self.shares_nested_text(call, values) {
            return None;
        }
        if SyntheticTemplate::builds(self.rust) {
            InlineFlows::new(context, call).view_elements(values);
        }
        Some(InlineFlows::new(context, call).value(values, &self.queries))
    }

    fn owned_argument(&self, call: Site) -> Option<SlotOwner> {
        self.template.owned_argument(call)
    }

    fn writes_text_at(&self, index: usize) -> bool {
        let TypeExprKind::Function(_, parameters, _) = self.rust.type_expr.where_body().kind()
        else {
            return false;
        };
        (parameters.get(index)).is_some_and(Self::refers_to_owned_text)
    }

    fn changes_in_place(&self) -> bool {
        self.template.changes_in_place()
    }

    fn made(
        &self,
        written: Representation,
        arguments: &[TextValue],
        call: Span,
    ) -> Option<TextValue> {
        self.template.made(written, arguments, call)
    }
}
