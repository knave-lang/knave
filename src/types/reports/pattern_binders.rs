use crate::core::{BindingId, Control, Expr, ExprKind, Pattern, PatternKind};

pub(in crate::types) struct PatternBinders;

impl PatternBinders {
    pub(in crate::types) fn inside(expr: &Expr) -> Vec<BindingId> {
        let mut binders = Vec::new();
        let mut pending = vec![expr];
        while let Some(expr) = pending.pop() {
            if let ExprKind::Control(Control::Match(_, arms)) = expr.kind() {
                binders.extend(arms.iter().flat_map(|arm| Self::of(&arm.pattern)));
            }
            pending.extend(expr.children());
        }
        binders
    }

    pub(in crate::types) fn of(pattern: &Pattern) -> Vec<BindingId> {
        match &pattern.kind {
            PatternKind::Bind(binding) | PatternKind::BareName { binding, .. } => vec![*binding],
            _ => pattern.nested().flat_map(Self::of).collect(),
        }
    }
}
