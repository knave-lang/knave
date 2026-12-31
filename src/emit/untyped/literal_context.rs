use crate::core::Literal;
use crate::emit::rust_fallback::RustFallback;
use crate::emit::type_context::TypeContext;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::emit) enum LiteralContext {
    Known,
    Awaited,
    Presumed,
    Unknown,
}

impl LiteralContext {
    pub(in crate::emit) fn within_an_argument(self) -> Self {
        match self {
            Self::Presumed => Self::Awaited,
            context => context,
        }
    }

    pub(in crate::emit) fn is_read_by(value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Literal(Literal::Number(number))) => {
                !RustFallback::gives(number, &value.ty)
            }
            TypedExprKind::Leaf(_) => false,
            _ => Self::may_hold_a_suffixed_number(&value.ty),
        }
    }

    fn may_hold_a_suffixed_number(ty: &Type) -> bool {
        match ty {
            Type::Primitive(primitive) => !RustFallback::is_never_suffixed(*primitive),
            Type::Named(_, arguments) => arguments.iter().any(Self::may_hold_a_suffixed_number),
            Type::Ref(_, inner) | Type::Mut(_, inner) => Self::may_hold_a_suffixed_number(inner),
            Type::Function(..) | Type::TraitObject(_) | Type::Var(_) | Type::Generic(_) => true,
        }
    }
}

impl From<TypeContext> for LiteralContext {
    fn from(context: TypeContext) -> Self {
        match context {
            TypeContext::Known => Self::Known,
            TypeContext::Unknown => Self::Unknown,
        }
    }
}
