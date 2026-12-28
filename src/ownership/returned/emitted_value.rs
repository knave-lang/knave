use super::generic_flows::GenericFlows;
use crate::core::PrimitiveType;
use crate::types::{PassedCall, Type, TypedExpr, TypedExprKind};

pub struct EmittedValue<'p> {
    value: &'p TypedExpr,
    choices: Vec<EmittedValue<'p>>,
    is_a_reference: bool,
}

impl<'p> EmittedValue<'p> {
    pub fn of_text(value: &'p TypedExpr, flows: GenericFlows<'p>) -> Option<Self> {
        Self::is_typed_as_text(value).then(|| Self::of(value, flows))
    }

    pub fn of(value: &'p TypedExpr, flows: GenericFlows<'p>) -> Self {
        let choices: Vec<Self> = (Self::values_given_by(value, flows).into_iter())
            .map(|choice| Self::of(choice, flows))
            .collect();
        Self {
            value,
            is_a_reference: value.ty.is_reference() || choices.iter().any(Self::is_a_reference),
            choices,
        }
    }

    fn values_given_by(value: &'p TypedExpr, flows: GenericFlows<'p>) -> Vec<&'p TypedExpr> {
        match &value.kind {
            _ if value.ty.is_reference() => Vec::new(),
            TypedExprKind::Control(control) => control.results(),
            TypedExprKind::Call(callee, arguments) => {
                flows.given_back_whole(PassedCall { callee, arguments })
            }
            _ => Vec::new(),
        }
    }

    pub fn value(&self) -> &'p TypedExpr {
        self.value
    }

    pub fn choices(&self) -> &[Self] {
        &self.choices
    }

    pub fn is_a_reference(&self) -> bool {
        self.is_a_reference
    }

    pub fn is_a_text(&self) -> bool {
        Self::is_typed_as_text(self.value)
    }

    fn is_typed_as_text(value: &TypedExpr) -> bool {
        matches!(value.ty, Type::Primitive(PrimitiveType::String))
    }
}
