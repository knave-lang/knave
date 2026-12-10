use super::fragment::Fragment;
use super::let_statement::LetStatement;
use super::lifted_statement_writer::LiftedStatementWriter;
use crate::types::{RustLeaf, Type, TypedBinder, TypedExpr, TypedExprKind, TypedLeaf};

pub struct LiftedTemporary {
    declaration: Declaration,
    value: Option<TypedExpr>,
}

enum Declaration {
    Temporary(String),
    Local(TypedBinder),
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

    pub fn declared_local(binder: TypedBinder, value: TypedExpr) -> (Self, TypedExpr) {
        let local = TypedExpr {
            kind: TypedExprKind::Leaf(TypedLeaf::Local(binder.binding)),
            ty: binder.ty.clone(),
            span: binder.span,
        };
        let span = value.span;
        let assignment =
            RustLeaf::new(Self::ASSIGNMENT).called_with_all(vec![local, value], Type::unit(), span);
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
        let assignment = self.value.map(|value| Self::assignment(&name, value));
        (Self::declared(name), assignment)
    }

    fn assignment(name: &str, value: TypedExpr) -> TypedExpr {
        RustLeaf::new(format!("{name} = {{0}}")).called_with(value, Type::unit())
    }

    pub fn statement(&self, emitter: &mut impl LiftedStatementWriter) -> Vec<Fragment> {
        let binding = match &self.declaration {
            Declaration::Temporary(name) => name.clone(),
            Declaration::Local(binder) => emitter.local_binding(binder),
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
