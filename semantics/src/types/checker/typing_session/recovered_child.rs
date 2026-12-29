use crate::core::{Expr, ExprKind, Literal};
use crate::diagnostic::Diagnostic;
use crate::types::access::{ReportAccess, SubstitutionAccess};
use crate::types::forms::ChildTyping;
use crate::types::reports::PatternBinders;
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct RecoveredChild<'e> {
    child: &'e Expr,
    ty: Option<Type>,
}

impl<'e> RecoveredChild<'e> {
    pub(super) fn of_any_type(child: &'e Expr) -> Self {
        Self { child, ty: None }
    }

    pub(super) fn expected(child: &'e Expr, ty: &Type) -> Self {
        Self {
            child,
            ty: Some(ty.clone()),
        }
    }

    pub(super) fn type_with<C>(
        self,
        context: &mut C,
        problem: Diagnostic,
    ) -> Result<TypedExpr, Diagnostic>
    where
        C: ReportAccess + SubstitutionAccess + ChildTyping,
    {
        if !context.reports().recovery.passes_over_errors() {
            return Err(problem);
        }
        self.type_unseen_operands(context)?;
        Ok(TypedExpr {
            kind: TypedExprKind::Leaf(TypedLeaf::Literal(Literal::Bool(false))),
            ty: self.ty.unwrap_or_else(|| context.unifier_mut().fresh()),
            span: self.child.span(),
        })
    }

    fn type_unseen_operands<C>(&self, context: &mut C) -> Result<(), Diagnostic>
    where
        C: ReportAccess + ChildTyping,
    {
        if self.binds_names() {
            return Ok(());
        }
        for operand in self.child.children() {
            if Self::holds_an_unseen_binder(operand, context) {
                context.type_child(operand)?;
            }
        }
        Ok(())
    }

    fn binds_names(&self) -> bool {
        matches!(self.child.kind(), ExprKind::Fn(_) | ExprKind::Control(_))
    }

    fn holds_an_unseen_binder(operand: &Expr, context: &impl ReportAccess) -> bool {
        let recovery = &context.reports().recovery;
        let mut binders = PatternBinders::inside(operand).into_iter();
        binders.any(|binding| recovery.binder(binding).is_none())
    }
}
