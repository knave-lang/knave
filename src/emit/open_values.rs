use super::called_templates::CalledTemplates;
use super::generic_callees::GenericCallees;
use super::type_origins::TypeOrigins;
use crate::core::{BindingKind, ParsedTemplate};
use crate::types::{PassedCall, Type, TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct OpenValues<'a> {
    callees: &'a GenericCallees<'a>,
}

impl<'a> OpenValues<'a> {
    pub(super) fn new(callees: &'a GenericCallees<'a>) -> Self {
        Self { callees }
    }

    pub(super) fn contain(&self, value: &TypedExpr) -> bool {
        let origins = TypeOrigins::new(self.callees).of(value);
        if origins.is_empty() {
            self.names_no_type(value)
        } else {
            origins.into_iter().all(|origin| self.contain(origin))
        }
    }

    fn names_no_type(&self, value: &TypedExpr) -> bool {
        let has_type_arguments =
            matches!(&value.ty, Type::Named(_, arguments) if !arguments.is_empty());
        has_type_arguments && self.is_untyped(value)
    }

    fn is_untyped(&self, value: &TypedExpr) -> bool {
        match PassedCall::of(value) {
            Some(call) => self.fills_an_untyped_template(call.callee),
            None => self.is_a_variant(value) || self.fills_an_untyped_template(value),
        }
    }

    fn is_a_variant(&self, value: &TypedExpr) -> bool {
        let bindings = &self.callees.program().bindings;
        matches!(value.kind, TypedExprKind::Leaf(TypedLeaf::Global(binding))
            if matches!(bindings.get(binding).kind(), BindingKind::Variant(..)))
    }

    fn fills_an_untyped_template(&self, target: &TypedExpr) -> bool {
        (CalledTemplates::new(self.callees.program(), self.callees.plan()))
            .of(target)
            .is_some_and(|template| {
                ParsedTemplate::parse(&template.template)
                    .is_ok_and(|parsed| parsed.named_type_parameters().next().is_none())
            })
    }
}
