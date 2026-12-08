use super::fragment::{Code, Fragment};
use super::let_statement::LetStatement;
use crate::types::{Borrow, ClosureKind, RustLeaf, Type, TypedArgument, TypedExpr, TypedExprKind};

pub struct LiftedTemporary {
    name: String,
    value: Option<TypedExpr>,
}

impl LiftedTemporary {
    pub fn bound(name: String, value: TypedExpr) -> Self {
        Self {
            name,
            value: Some(value),
        }
    }

    pub fn declared(name: String) -> Self {
        Self { name, value: None }
    }

    pub fn declared_apart(self) -> (Self, Option<TypedExpr>) {
        let assignment = self.value.map(|value| Self::assignment(&self.name, value));
        (Self::declared(self.name), assignment)
    }

    fn assignment(name: &str, value: TypedExpr) -> TypedExpr {
        let span = value.span;
        let callee_type = Type::Function(
            ClosureKind::Fn,
            vec![value.ty.clone()],
            Box::new(Type::unit()),
        );
        let callee = RustLeaf::new(format!("{name} = {{0}}")).typed(callee_type, span);
        let argument = TypedArgument {
            value,
            borrow: Borrow::None,
        };
        TypedExpr {
            kind: TypedExprKind::Call(Box::new(callee), vec![argument]),
            ty: Type::unit(),
            span,
        }
    }

    pub fn statement(&self, emit: impl FnOnce(&TypedExpr) -> Code) -> Vec<Fragment> {
        let statement = match &self.value {
            Some(value) => LetStatement::new(self.name.as_str(), emit(value)),
            None => LetStatement::declared(self.name.as_str()),
        };
        statement.fragments()
    }

    #[cfg(test)]
    pub fn value(&self) -> Option<&TypedExpr> {
        self.value.as_ref()
    }
}
