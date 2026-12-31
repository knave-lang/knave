use super::{TypeExpr, TypeExprKind};
use crate::core::BindingId;

pub struct VariableReplacement<'r> {
    variable: BindingId,
    replacement: &'r TypeExpr,
}

impl<'r> VariableReplacement<'r> {
    pub fn new(variable: BindingId, replacement: &'r TypeExpr) -> Self {
        Self {
            variable,
            replacement,
        }
    }

    pub fn within(&self, written: &TypeExpr) -> TypeExpr {
        let kind = match written.kind() {
            TypeExprKind::Named(binding, _) if *binding == self.variable => {
                self.replacement.kind().clone()
            }
            TypeExprKind::Named(binding, arguments) => {
                TypeExprKind::Named(*binding, self.within_each(arguments))
            }
            TypeExprKind::Function(kind, parameters, result) => TypeExprKind::Function(
                *kind,
                self.within_each(parameters),
                Box::new(self.within(result)),
            ),
            TypeExprKind::Reference(kind, lifetime, inner) => {
                TypeExprKind::Reference(*kind, *lifetime, Box::new(self.within(inner)))
            }
            other => other.clone(),
        };
        TypeExpr::new(kind, written.span())
    }

    fn within_each(&self, written: &[TypeExpr]) -> Vec<TypeExpr> {
        written.iter().map(|part| self.within(part)).collect()
    }
}
