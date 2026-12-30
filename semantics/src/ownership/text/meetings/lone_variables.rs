use crate::core::{TextOrigin, TypeExpr, TypeExprKind};
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf};

pub struct LoneVariables<'t> {
    signature: Option<&'t TypeExpr>,
}

impl<'t> LoneVariables<'t> {
    pub fn of(callee: &'t TypedExpr) -> Self {
        let signature = match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Rust(template))
                if template.origin == TextOrigin::Embedded && template.native.is_some() =>
            {
                Some(template.type_expr.where_body())
            }
            _ => None,
        };
        Self { signature }
    }

    pub fn are_lent_at(&self, position: usize) -> bool {
        self.signature
            .and_then(|signature| Some((signature, Self::referent(signature, position)?)))
            .is_some_and(|(signature, referent)| Self::appears_once(signature, referent))
    }

    fn referent(signature: &TypeExpr, position: usize) -> Option<&TypeExpr> {
        let TypeExprKind::Function(_, parameters, _) = signature.kind() else {
            return None;
        };
        match parameters.get(position)?.kind() {
            TypeExprKind::Reference(_, _, referent) => Some(referent),
            _ => None,
        }
    }

    fn appears_once(signature: &TypeExpr, referent: &TypeExpr) -> bool {
        let TypeExprKind::Named(variable, _) = referent.kind() else {
            return false;
        };
        let uses = (signature.named_bindings().into_iter()).filter(|named| named == variable);
        uses.count() == 1
    }
}
