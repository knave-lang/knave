use crate::core::{BindingId, BodyItem, Control, Expr, ExprKind, Lambda, Leaf};
use crate::source::Span;

#[derive(Default)]
pub(super) struct ReturnedParameters {
    arguments: Vec<(BindingId, Span)>,
}

impl ReturnedParameters {
    pub(super) fn of(lambda: &Lambda) -> Self {
        let arguments = Self::returned_call_arguments(lambda.body.items.last())
            .iter()
            .filter_map(Self::variable)
            .filter(|(binding, _)| lambda.params.iter().any(|param| param.binding == *binding))
            .collect();
        Self { arguments }
    }

    pub(super) fn contain(&self, argument: &Expr) -> bool {
        Self::variable(argument).is_some_and(|variable| self.arguments.contains(&variable))
    }

    fn returned_call_arguments(last: Option<&BodyItem>) -> &[Expr] {
        let Some(BodyItem::Expr(returned)) = last else {
            return &[];
        };
        match returned.kind() {
            ExprKind::Call(_, arguments) => arguments,
            ExprKind::Control(Control::Block(block)) => {
                Self::returned_call_arguments(block.items.last())
            }
            _ => &[],
        }
    }

    fn variable(argument: &Expr) -> Option<(BindingId, Span)> {
        match argument.kind() {
            ExprKind::Leaf(Leaf::Var(binding)) => Some((*binding, argument.span())),
            _ => None,
        }
    }
}
