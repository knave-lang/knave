use super::fragment::Fragment;
use super::let_statement::LetStatement;
use super::lifted_statement_writer::LiftedStatementWriter;
use crate::core::BindingId;
use crate::types::{RustLeaf, Type, TypedBinder, TypedExpr, TypedExprKind, TypedLeaf};

pub struct LiftedTemporary {
    declaration: Declaration,
    value: Option<TypedExpr>,
}

enum Declaration {
    Temporary(String),
    Local(TypedBinder),
    KeptBinder(TypedBinder),
}

impl LiftedTemporary {
    const ASSIGNMENT: &'static str = "{0} = {1}";

    pub fn bound(name: String, value: TypedExpr) -> Self {
        Self {
            declaration: Declaration::Temporary(name),
            value: Some(value),
        }
    }

    pub fn declared(name: String) -> Self {
        Self {
            declaration: Declaration::Temporary(name),
            value: None,
        }
    }

    pub fn kept_binder(binder: TypedBinder) -> Self {
        Self {
            declaration: Declaration::KeptBinder(binder),
            value: None,
        }
    }

    pub fn local(&self) -> Option<BindingId> {
        match &self.declaration {
            Declaration::Temporary(_) => None,
            Declaration::Local(binder) | Declaration::KeptBinder(binder) => Some(binder.binding),
        }
    }

    pub fn declared_local(binder: TypedBinder, value: TypedExpr) -> (Self, TypedExpr) {
        let local = TypedExpr {
            kind: TypedExprKind::Leaf(TypedLeaf::Local(binder.binding)),
            ty: binder.ty.clone(),
            span: binder.span,
        };
        let assignment = Self::assignment(local, value);
        let declaration = Self {
            declaration: Declaration::Local(binder),
            value: None,
        };
        (declaration, assignment)
    }

    pub fn declared_apart(self) -> (Self, Option<TypedExpr>) {
        let Declaration::Temporary(name) = self.declaration else {
            return (self, None);
        };
        let assignment = self.value.map(|value| {
            let temporary = RustLeaf::new(name.clone()).typed(value.ty.clone(), value.span);
            Self::assignment(temporary, value)
        });
        (Self::declared(name), assignment)
    }

    fn assignment(target: TypedExpr, value: TypedExpr) -> TypedExpr {
        let span = value.span;
        RustLeaf::new(Self::ASSIGNMENT).called_with_all(vec![target, value], Type::unit(), span)
    }

    pub fn statement(&self, emitter: &mut impl LiftedStatementWriter) -> Vec<Fragment> {
        let binding = match &self.declaration {
            Declaration::Temporary(name) => name.clone(),
            Declaration::Local(binder) => emitter.local_binding(binder),
            Declaration::KeptBinder(binder) => emitter.kept_binder(binder),
        };
        let statement = match &self.value {
            Some(value) => LetStatement::new(binding, emitter.lifted_value(value)),
            None => LetStatement::declared(binding),
        };
        statement.fragments()
    }

    #[cfg(test)]
    pub fn value(&self) -> Option<&TypedExpr> {
        self.value.as_ref()
    }
}
