use crate::core::{TypeExpr, TypeExprKind};
use crate::types::ty::Type;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::types) enum WrittenExtent {
    Nowhere,
    Outermost,
    Whole,
}

impl WrittenExtent {
    pub(in crate::types) fn of_text(text: &TypeExpr) -> Self {
        if Self::has_hole(text.where_body()) {
            Self::Nowhere
        } else {
            Self::Whole
        }
    }

    pub(in crate::types) fn of_declared(declared: &Type) -> Self {
        match declared {
            Type::Generic(_) => Self::Nowhere,
            _ if declared.has_vars() => Self::Nowhere,
            _ if declared.is_concrete() => Self::Whole,
            _ => Self::Outermost,
        }
    }

    pub(in crate::types) fn of_declared_parameter(declared: &Type, position: usize) -> Self {
        declared
            .parameters()
            .and_then(|parameters| parameters.get(position))
            .map_or(Self::Nowhere, Self::of_declared)
    }

    pub(in crate::types) fn of_parts(self, ty: &Type) -> Self {
        match (self, ty) {
            (_, Type::Var(_)) | (Self::Nowhere | Self::Outermost, _) => Self::Nowhere,
            (Self::Whole, _) => Self::Whole,
        }
    }

    pub(in crate::types) fn writes_function(self, ty: &Type) -> bool {
        self != Self::Nowhere && matches!(ty, Type::Function(..))
    }

    fn has_hole(text: &TypeExpr) -> bool {
        matches!(text.kind(), TypeExprKind::Hole) || text.parts().into_iter().any(Self::has_hole)
    }
}

#[cfg(test)]
mod tests {
    use super::WrittenExtent;
    use crate::core::{ClosureKind, PrimitiveType, TypeExpr, TypeExprKind};
    use crate::source::{SourceId, Span};
    use crate::types::ty::{GenericId, Type, TypeVar};

    struct ExtentFixture;

    impl ExtentFixture {
        fn text(kind: TypeExprKind) -> TypeExpr {
            TypeExpr::new(kind, Span::new(SourceId::new(0), 0..0))
        }

        fn integer_text() -> TypeExpr {
            Self::text(TypeExprKind::Primitive(PrimitiveType::I64))
        }

        fn function_text(parameter: TypeExpr) -> TypeExpr {
            Self::text(TypeExprKind::Function(
                ClosureKind::Fn,
                vec![parameter],
                Box::new(Self::integer_text()),
            ))
        }

        fn function(parameter: Type) -> Type {
            Type::Function(ClosureKind::Fn, vec![parameter], Box::new(Type::bool()))
        }

        fn generic() -> Type {
            Type::Generic(GenericId::new(0))
        }
    }

    #[test]
    fn a_text_without_a_hole_writes_the_whole_type() {
        let text = ExtentFixture::function_text(ExtentFixture::integer_text());
        assert_eq!(WrittenExtent::of_text(&text), WrittenExtent::Whole);
    }

    #[test]
    fn a_hole_writes_nothing() {
        let hole = ExtentFixture::text(TypeExprKind::Hole);
        assert_eq!(WrittenExtent::of_text(&hole), WrittenExtent::Nowhere);
    }

    #[test]
    fn a_text_around_a_hole_writes_nothing() {
        let text = ExtentFixture::function_text(ExtentFixture::text(TypeExprKind::Hole));
        assert_eq!(WrittenExtent::of_text(&text), WrittenExtent::Nowhere);
    }

    #[test]
    fn a_where_around_a_hole_writes_nothing() {
        let body = ExtentFixture::function_text(ExtentFixture::text(TypeExprKind::Hole));
        let text = ExtentFixture::text(TypeExprKind::Where(Vec::new(), Box::new(body)));
        assert_eq!(WrittenExtent::of_text(&text), WrittenExtent::Nowhere);
    }

    #[test]
    fn a_declaration_around_a_hole_writes_nothing() {
        let declared = ExtentFixture::function(Type::Var(TypeVar::new(0)));
        let written = WrittenExtent::of_declared(&declared);
        assert_eq!(written, WrittenExtent::Nowhere);
    }

    #[test]
    fn a_declared_type_parameter_writes_nothing() {
        let written = WrittenExtent::of_declared(&ExtentFixture::generic());
        assert_eq!(written, WrittenExtent::Nowhere);
    }

    #[test]
    fn a_declaration_around_a_type_parameter_writes_its_outermost_type() {
        let declared = ExtentFixture::function(ExtentFixture::generic());
        let written = WrittenExtent::of_declared(&declared);
        assert_eq!(written, WrittenExtent::Outermost);
    }

    #[test]
    fn the_parts_of_a_written_type_are_written() {
        let written = WrittenExtent::Whole.of_parts(&ExtentFixture::function(Type::bool()));
        assert_eq!(written, WrittenExtent::Whole);
    }

    #[test]
    fn the_parts_of_an_outermost_type_are_not_written() {
        let written = WrittenExtent::Outermost.of_parts(&ExtentFixture::function(Type::bool()));
        assert_eq!(written, WrittenExtent::Nowhere);
    }

    #[test]
    fn a_variable_in_a_written_type_hides_no_written_part() {
        let written = WrittenExtent::Whole.of_parts(&Type::Var(TypeVar::new(0)));
        assert_eq!(written, WrittenExtent::Nowhere);
    }
}
