use super::{BuiltinFunctions, MacroCodeLeaf};
use crate::core::{Builtin, Literal, PrimitiveType};
use crate::reader::Form;
use crate::source::Span;
use crate::types::forms::{LiteralUnknowns, LiteralValue, Unknowns};
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf};
use crate::types::unifier::LiteralKind;

pub(in crate::types) struct MacroCodeTyping {
    span: Span,
}

impl MacroCodeTyping {
    pub(in crate::types) fn at(span: Span) -> Self {
        Self { span }
    }

    pub(in crate::types) fn literal<C: LiteralUnknowns>(
        &self,
        context: &mut C,
        literal: &Literal,
    ) -> TypedExpr {
        let ty = context.fresh_literal(LiteralKind::of(literal));
        LiteralValue::new(literal, self.span).typed(ty)
    }

    pub(in crate::types) fn quote(&self, datum: &Form) -> TypedExpr {
        let leaf = MacroCodeLeaf::Quote(datum.clone());
        self.typed(
            TypedLeaf::MacroCode(leaf),
            Type::Primitive(PrimitiveType::Form),
        )
    }

    pub(in crate::types) fn builtin<C: Unknowns>(
        &self,
        context: &mut C,
        builtin: Builtin,
    ) -> TypedExpr {
        let leaf = MacroCodeLeaf::Builtin(builtin);
        self.typed(
            TypedLeaf::MacroCode(leaf),
            BuiltinFunctions::type_as_value(context, builtin),
        )
    }

    fn typed(&self, leaf: TypedLeaf, ty: Type) -> TypedExpr {
        TypedExpr {
            kind: TypedExprKind::Leaf(leaf),
            ty,
            span: self.span,
        }
    }
}
