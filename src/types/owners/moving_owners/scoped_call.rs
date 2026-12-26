use super::call_scope::ScopedValue;
use super::value_part::ValuePart;
use crate::types::typed::{TypedArgument, TypedExpr, TypedExprKind};

pub(super) struct ScopedCall<'p> {
    pub(super) callee: ScopedValue<'p>,
    pub(super) value: ScopedValue<'p>,
    arguments: &'p [TypedArgument],
}

impl<'p> ScopedCall<'p> {
    pub(super) fn written_as(value: &ScopedValue<'p>) -> Option<Self> {
        let TypedExprKind::Call(callee, arguments) = &value.value.kind else {
            return None;
        };
        Some(Self {
            callee: Self::operand(callee, value),
            value: value.clone(),
            arguments,
        })
    }

    pub(super) fn arguments(&self) -> Vec<ScopedValue<'p>> {
        (self.arguments.iter())
            .map(|argument| Self::operand(&argument.value, &self.value))
            .collect()
    }

    pub(super) fn argument_parts(&self, parts: Vec<(usize, ValuePart)>) -> Vec<ScopedValue<'p>> {
        let arguments = self.arguments();
        (parts.into_iter())
            .filter_map(|(position, part)| Some(arguments.get(position)?.with_part(part)))
            .collect()
    }

    fn operand(operand: &'p TypedExpr, call: &ScopedValue<'p>) -> ScopedValue<'p> {
        ScopedValue::whole(operand, &call.scope)
    }
}
