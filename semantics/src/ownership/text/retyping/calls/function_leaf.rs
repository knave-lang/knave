use crate::ownership::text::retyping::decided_text::DecidedText;
use crate::types::{Type, TypedExpr, TypedExprKind};

pub struct FunctionLeaf<'v> {
    value: &'v mut TypedExpr,
}

impl<'v> FunctionLeaf<'v> {
    pub fn of(value: &'v mut TypedExpr) -> Option<Self> {
        let is_function = value.ty.function_result().is_some();
        (is_function && matches!(value.kind, TypedExprKind::Leaf(_))).then_some(Self { value })
    }

    pub fn take_text_as(self, expected: &Type) {
        let (Type::Function(_, parameters, _), Some(given)) =
            (&mut self.value.ty, expected.parameters())
        else {
            return;
        };
        for (parameter, given) in parameters.iter_mut().zip(given) {
            if Self::holds_the_same_layers(parameter, given) {
                parameter.clone_from(given);
            }
        }
    }

    fn holds_the_same_layers(parameter: &Type, given: &Type) -> bool {
        DecidedText::of(parameter).is_some()
            && DecidedText::of(given).is_some()
            && parameter.reference_depth() == given.reference_depth()
    }
}
