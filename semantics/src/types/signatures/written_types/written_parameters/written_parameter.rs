use super::written_extent::WrittenExtent;
use crate::core::{TypeExpr, TypeExprKind};

#[derive(Clone, Copy)]
pub(in crate::types) struct WrittenParameter {
    extent: WrittenExtent,
    annotated_as_function: bool,
}

impl WrittenParameter {
    pub(in crate::types) fn annotated(annotation: &TypeExpr) -> Self {
        let extent = WrittenExtent::of_text(annotation);
        let is_function = matches!(annotation.kind(), TypeExprKind::Function(..));
        Self {
            extent,
            annotated_as_function: is_function && extent == WrittenExtent::Whole,
        }
    }

    pub(in crate::types) fn signed(signature: WrittenExtent) -> Self {
        Self {
            extent: signature,
            annotated_as_function: false,
        }
    }

    pub(super) fn extent(self) -> WrittenExtent {
        self.extent
    }

    pub(super) fn is_annotated_as_function(self) -> bool {
        self.annotated_as_function
    }
}

#[cfg(test)]
mod tests {
    use super::WrittenParameter;
    use crate::core::{ClosureKind, PrimitiveType, TypeExpr, TypeExprKind};
    use crate::source::{SourceId, Span};
    use crate::types::signatures::written_types::written_parameters::written_extent::WrittenExtent;

    struct ParameterFixture;

    impl ParameterFixture {
        fn text(kind: TypeExprKind) -> TypeExpr {
            TypeExpr::new(kind, Span::new(SourceId::new(0), 0..0))
        }

        fn integer() -> TypeExpr {
            Self::text(TypeExprKind::Primitive(PrimitiveType::I64))
        }

        fn function_giving(result: TypeExpr) -> TypeExpr {
            let result = Box::new(result);
            Self::text(TypeExprKind::Function(ClosureKind::Fn, Vec::new(), result))
        }
    }

    #[test]
    fn a_full_function_annotation_is_a_function() {
        let annotation = ParameterFixture::function_giving(ParameterFixture::integer());
        assert!(WrittenParameter::annotated(&annotation).is_annotated_as_function());
    }

    #[test]
    fn a_function_annotation_with_a_hole_is_no_function() {
        let hole = ParameterFixture::text(TypeExprKind::Hole);
        let annotation = ParameterFixture::function_giving(hole);
        assert!(!WrittenParameter::annotated(&annotation).is_annotated_as_function());
    }

    #[test]
    fn an_annotation_of_another_type_is_no_function() {
        let annotation = ParameterFixture::integer();
        assert!(!WrittenParameter::annotated(&annotation).is_annotated_as_function());
    }

    #[test]
    fn a_signed_parameter_has_the_extent_of_its_signature() {
        let parameter = WrittenParameter::signed(WrittenExtent::Whole);
        assert_eq!(parameter.extent(), WrittenExtent::Whole);
    }
}
