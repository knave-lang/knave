use super::TextViewing;
use crate::core::{Arm, Literal, PatternKind, PrimitiveType};
use crate::diagnostic::Diagnostic;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

pub(in crate::types) struct MatchedText<'a> {
    arms: &'a [Arm],
}

impl<'a> MatchedText<'a> {
    pub(in crate::types) fn new(arms: &'a [Arm]) -> Self {
        Self { arms }
    }

    pub(in crate::types) fn viewed<C: TextViewing>(
        &self,
        context: &mut C,
        value: TypedExpr,
    ) -> Result<TypedExpr, Diagnostic> {
        if self.has_text_literal() && Self::is_owned_text(&value.ty) {
            context.viewed_text(value)
        } else {
            Ok(value)
        }
    }

    fn has_text_literal(&self) -> bool {
        self.arms
            .iter()
            .any(|arm| matches!(arm.pattern.kind, PatternKind::Literal(Literal::String(_))))
    }

    fn is_owned_text(ty: &Type) -> bool {
        let owned = |text: &Type| matches!(text, Type::Primitive(PrimitiveType::String));
        match ty {
            Type::Ref(_, referent) => owned(referent),
            other => owned(other),
        }
    }
}
