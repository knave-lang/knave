use super::ty::Type;
use crate::source::Span;

pub(super) struct KeyBorrow {
    pub(super) key: Type,
    pub(super) argument: Type,
    pub(super) span: Span,
}

impl KeyBorrow {
    pub(super) fn resolved_with(&self, resolve: impl Fn(&Type) -> Type) -> Self {
        Self {
            key: resolve(&self.key),
            argument: resolve(&self.argument),
            span: self.span,
        }
    }

    pub(super) fn query(&self) -> &Type {
        self.argument.referent()
    }

    pub(super) fn is_of_a_type_parameter(&self) -> bool {
        matches!(self.key, Type::Generic(_)) || matches!(self.query(), Type::Generic(_))
    }

    pub(super) fn is_decided(&self) -> bool {
        !self.key.is_unknown() && !self.query().is_unknown()
    }
}
