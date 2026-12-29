use super::fragment::Fragment;
use super::lifted_declaration::LiftedDeclaration;
use super::lifted_statement_writer::LiftedStatementWriter;
use crate::core::BindingId;
use crate::types::{RustLeaf, Type, TypedBinder, TypedExpr, TypedExprKind, TypedLeaf};

pub struct LiftedTemporary {
    declaration: LiftedDeclaration,
    value: Option<TypedExpr>,
}

impl LiftedTemporary {
    const ASSIGNMENT: &'static str = "{0} = {1}";

    pub fn bound(name: String, value: TypedExpr) -> Self {
        Self {
            declaration: LiftedDeclaration::Temporary(name),
            value: Some(value),
        }
    }

    pub fn declared(declaration: LiftedDeclaration) -> Self {
        Self {
            declaration,
            value: None,
        }
    }

    pub fn local(&self) -> Option<BindingId> {
        self.declaration.local()
    }

    pub fn declared_local(binder: TypedBinder, value: TypedExpr) -> (Self, TypedExpr) {
        let local = TypedExpr {
            kind: TypedExprKind::Leaf(TypedLeaf::Local(binder.binding)),
            ty: binder.ty.clone(),
            span: binder.span,
        };
        let assignment = Self::assignment(local, value);
        (Self::declared(LiftedDeclaration::Local(binder)), assignment)
    }

    pub fn declared_apart(self) -> (Self, Option<TypedExpr>) {
        let LiftedDeclaration::Temporary(name) = self.declaration else {
            return (self, None);
        };
        let assignment = self.value.map(|value| {
            let temporary = RustLeaf::new(name.clone()).typed(value.ty.clone(), value.span);
            Self::assignment(temporary, value)
        });
        (
            Self::declared(LiftedDeclaration::Temporary(name)),
            assignment,
        )
    }

    fn assignment(target: TypedExpr, value: TypedExpr) -> TypedExpr {
        let span = value.span;
        RustLeaf::new(Self::ASSIGNMENT).called_with_all(vec![target, value], Type::unit(), span)
    }

    pub fn statement(&self, emitter: &mut impl LiftedStatementWriter) -> Vec<Fragment> {
        (self.declaration).statement(self.value.as_ref(), emitter)
    }

    #[cfg(test)]
    pub fn value(&self) -> Option<&TypedExpr> {
        self.value.as_ref()
    }
}
