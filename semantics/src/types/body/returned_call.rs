use crate::core::{BodyItem, Control, Expr, ExprKind, Lambda, Leaf};

pub(in crate::types) struct ReturnedCall {
    arguments: *const [Expr],
    parameter_positions: Vec<usize>,
}

impl ReturnedCall {
    pub(in crate::types) fn of(lambda: &Lambda) -> Option<Self> {
        let arguments = Self::returned_arguments(lambda.body.items.last()?)?;
        let parameter_positions = (arguments.iter().enumerate())
            .filter(|(_, argument)| Self::is_parameter(lambda, argument))
            .map(|(position, _)| position)
            .collect();
        Some(Self {
            arguments,
            parameter_positions,
        })
    }

    pub(in crate::types) fn parameter_positions(&self, arguments: &[Expr]) -> &[usize] {
        if std::ptr::eq(self.arguments, arguments) {
            &self.parameter_positions
        } else {
            &[]
        }
    }

    fn returned_arguments(last: &BodyItem) -> Option<&[Expr]> {
        let BodyItem::Expr(returned) = last else {
            return None;
        };
        match returned.kind() {
            ExprKind::Call(_, arguments) => Some(arguments),
            ExprKind::Control(Control::Block(block)) => {
                Self::returned_arguments(block.items.last()?)
            }
            _ => None,
        }
    }

    fn is_parameter(lambda: &Lambda, argument: &Expr) -> bool {
        let ExprKind::Leaf(Leaf::Var(binding)) = argument.kind() else {
            return false;
        };
        lambda.params.iter().any(|param| param.binding == *binding)
    }
}
