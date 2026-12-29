use super::value_types::ValueTypes;
use crate::diagnostic::{Diagnostic, Label};
use crate::source::Span;
use crate::types::{ProgramDefinitions, Type, TypedExpr, TypedExprKind, TypedProgram};

pub(super) struct LentValue<'r> {
    span: Span,
    program: &'r TypedProgram,
}

impl<'r> LentValue<'r> {
    pub(super) fn of(conflict: &Diagnostic, program: &'r TypedProgram) -> Self {
        let changed = conflict.primary().span();
        Self {
            span: conflict.labels().nth(1).map_or(changed, Label::span),
            program,
        }
    }

    pub(super) fn is_copied(&self) -> bool {
        self.types(Self::behind_a_change).are_copied(self.program)
    }

    fn behind_a_change(ty: &Type) -> &Type {
        match ty {
            Type::Mut(_, referent) => referent,
            _ => ty,
        }
    }

    pub(super) fn may_be_copied_later(&self) -> bool {
        let types = self.types(Type::referent);
        types.are_learned_after(self.program) || types.are_copied(self.program)
    }

    fn types(&self, behind: impl Fn(&Type) -> &Type) -> ValueTypes {
        let values = (self.expressions_around().into_iter()).filter(|expr| expr.span == self.span);
        ValueTypes::of(values.map(|value| behind(&value.ty).clone()).collect())
    }

    pub(super) fn has_a_written_borrow(&self) -> bool {
        (self.expressions_around().into_iter()).any(|expr| self.is_the_borrow(expr))
    }

    fn is_the_borrow(&self, expr: &TypedExpr) -> bool {
        matches!(&expr.kind, TypedExprKind::Borrow(_, lent) if lent.span == self.span)
            && expr.span != self.span
    }

    fn expressions_around(&self) -> Vec<&'r TypedExpr> {
        let mut found = Vec::new();
        let definitions = ProgramDefinitions::new(self.program).iter();
        for definition in definitions.filter(|definition| definition.span.contains(self.span)) {
            Self::collect(&definition.value, &mut found);
        }
        found
    }

    fn collect(expr: &'r TypedExpr, found: &mut Vec<&'r TypedExpr>) {
        found.push(expr);
        for child in expr.children() {
            Self::collect(child, found);
        }
    }
}
