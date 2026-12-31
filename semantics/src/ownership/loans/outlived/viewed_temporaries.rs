use crate::types::owners::LentView;
use crate::types::{DefinitionTable, PassedCall, TypedArgument, TypedExpr, TypedExprKind};

pub struct ViewedTemporaries<'b> {
    definitions: &'b DefinitionTable<'b>,
    definition: &'b TypedExpr,
}

impl<'b> ViewedTemporaries<'b> {
    pub fn new(definitions: &'b DefinitionTable<'b>, definition: &'b TypedExpr) -> Self {
        Self {
            definitions,
            definition,
        }
    }

    pub fn include(&self, temporary: &TypedExpr) -> bool {
        self.are_lent_within(self.definition, temporary)
    }

    fn are_lent_within(&self, expr: &TypedExpr, temporary: &TypedExpr) -> bool {
        PassedCall::of(expr).is_some_and(|call| self.are_lent_to(call, temporary))
            || (expr.children().into_iter())
                .filter(|child| child.span.contains(temporary.span))
                .any(|child| self.are_lent_within(child, temporary))
    }

    fn are_lent_to(&self, call: PassedCall<'_>, temporary: &TypedExpr) -> bool {
        let position = (call.arguments.iter())
            .position(|argument| std::ptr::eq(Self::lent_value(argument), temporary));
        position
            .filter(|_| self.definitions.called_template(call.callee).is_none())
            .and_then(|position| call.callee.ty.parameters()?.get(position))
            .zip(self.definitions.called_template(Self::callee_of(temporary)))
            .is_some_and(|(parameter, template)| {
                (template.lent.as_deref())
                    .is_some_and(|lent| LentView::new(&lent.target).is_taken_by(parameter))
            })
    }

    fn lent_value(argument: &TypedArgument) -> &TypedExpr {
        match &argument.value.kind {
            TypedExprKind::Borrow(_, value) => value,
            _ => &argument.value,
        }
    }

    fn callee_of(temporary: &TypedExpr) -> &TypedExpr {
        PassedCall::of(temporary).map_or(temporary, |call| call.callee)
    }
}
