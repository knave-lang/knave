use crate::core::{Arm, Literal, PatternKind, PrimitiveType};
use crate::diagnostic::Diagnostic;
use crate::types::forms::TextViewing;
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
        if self.has_text_literal() && Self::is_viewable_text(&value.ty) {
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

    fn is_viewable_text(ty: &Type) -> bool {
        let is_string =
            |candidate: &Type| matches!(candidate, Type::Primitive(PrimitiveType::String));
        match ty {
            Type::Ref(_, referent) => is_string(referent),
            other => is_string(other),
        }
    }
}
