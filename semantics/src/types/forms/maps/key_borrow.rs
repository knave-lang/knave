use crate::source::Span;
use crate::types::ty::Type;

pub(in crate::types) struct KeyBorrow {
    pub(in crate::types) key: Type,
    pub(in crate::types) argument: Type,
    pub(in crate::types) span: Span,
}

impl KeyBorrow {
    pub(in crate::types) fn resolved_with(&self, resolve: impl Fn(&Type) -> Type) -> Self {
        Self {
            key: resolve(&self.key),
            argument: resolve(&self.argument),
            span: self.span,
        }
    }

    pub(in crate::types) fn query(&self) -> &Type {
        self.argument.referent()
    }

    pub(in crate::types) fn is_of_a_type_parameter(&self) -> bool {
        matches!(self.key, Type::Generic(_)) || matches!(self.query(), Type::Generic(_))
    }

    pub(in crate::types) fn is_decided(&self) -> bool {
        !self.key.is_unknown() && !self.query().is_unknown()
    }
}

#[cfg(test)]
mod tests {
    use super::KeyBorrow;
    use crate::source::{SourceId, Span};
    use crate::types::ty::{GenericId, Type};

    struct BorrowFixture;

    impl BorrowFixture {
        fn parameter() -> Type {
            Type::Generic(GenericId::new(0))
        }

        fn borrow(key: Type, query: Type) -> KeyBorrow {
            KeyBorrow {
                key,
                argument: Type::shared(query),
                span: Span::new(SourceId::new(0), 0..1),
            }
        }
    }

    #[test]
    fn a_key_or_a_query_of_a_type_parameter_is_of_one() {
        let of_the_key = BorrowFixture::borrow(BorrowFixture::parameter(), Type::bool());
        let of_the_query = BorrowFixture::borrow(Type::bool(), BorrowFixture::parameter());
        assert!(of_the_key.is_of_a_type_parameter());
        assert!(of_the_query.is_of_a_type_parameter());
    }

    #[test]
    fn a_parameter_inside_a_key_does_not_make_the_borrow_of_one() {
        let inside = Type::shared(BorrowFixture::parameter());
        assert!(!BorrowFixture::borrow(inside, Type::bool()).is_of_a_type_parameter());
    }
}
