use super::passing::ParamMode;
use super::ty::Type;
use super::typed::{Borrow, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf, TypedStructExpr};
use crate::core::{BindingId, ReferenceKind};

impl TypedArgument {
    pub fn lends_its_value(&self) -> bool {
        matches!(self.borrow, Borrow::Shared | Borrow::Mutable) && !self.value.ty.is_reference()
    }

    pub fn layers_collapsed_onto_a_shared_reference(&self) -> Option<usize> {
        let Borrow::Collapse(levels) = self.borrow else {
            return None;
        };
        let mut layer = &self.value.ty;
        for _ in 0..levels {
            let (Type::Ref(_, inner) | Type::Mut(_, inner)) = layer else {
                return None;
            };
            layer = inner;
        }
        matches!(layer, Type::Ref(..)).then_some(levels)
    }

    pub fn layers_taken_off_for(&self, parameter: Option<&Type>) -> usize {
        match self.borrow {
            Borrow::Deref(layers) | Borrow::Collapse(layers) => layers,
            _ => parameter
                .filter(|parameter| parameter.is_reference())
                .map_or(0, |parameter| {
                    (self.value.ty.depth_of_references_and_muts())
                        .saturating_sub(parameter.depth_of_references_and_muts())
                }),
        }
    }

    pub fn lends_field_place_to(&self, mode: Option<ParamMode>) -> bool {
        mode == Some(ParamMode::Mut) && self.lends_its_place() && self.passes_field_place()
    }

    pub fn lend_place_mutably(&mut self) {
        self.borrow = Borrow::Mutable;
        if let Type::Ref(_, place) = &self.value.ty {
            self.value.ty = place.as_ref().clone();
        }
    }

    fn lends_its_place(&self) -> bool {
        matches!(self.borrow, Borrow::Passthrough | Borrow::Mutable)
    }

    fn passes_field_place(&self) -> bool {
        let reads_field = matches!(
            self.value.kind,
            TypedExprKind::Struct(TypedStructExpr::Field(..))
        );
        reads_field && self.value.is_place()
    }

    pub fn passes_reference_as_is(&self, parameter: &Type) -> bool {
        self.borrow == Borrow::Shared
            && self.value.ty.is_reference()
            && matches!(parameter, Type::Ref(_, referent) if **referent == self.value.ty)
    }

    pub fn write_shared_borrow(&mut self) {
        let value = self.value.clone();
        self.value = TypedExpr {
            ty: Type::shared(value.ty.clone()),
            span: value.span,
            kind: TypedExprKind::Borrow(ReferenceKind::Shared, Box::new(value)),
        };
        self.borrow = Borrow::None;
    }

    pub fn passes_local(&self, binding: BindingId) -> bool {
        let value = match &self.value.kind {
            TypedExprKind::Deref(copied) => copied,
            _ => &self.value,
        };
        matches!(value.kind, TypedExprKind::Leaf(TypedLeaf::Local(local)) if local == binding)
    }
}

#[cfg(test)]
mod tests {
    use crate::core::{BindingId, FieldLabel, FieldSpelling, Literal, PrimitiveType};
    use crate::source::{SourceId, Span};
    use crate::types::{
        Borrow, ParamMode, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf,
        TypedStructExpr,
    };

    struct ArgumentFixture;

    impl ArgumentFixture {
        fn collapsed(ty: Type, levels: usize) -> Option<usize> {
            let borrow = Borrow::Collapse(levels);
            TypedArgument {
                value: Self::literal(ty),
                borrow,
            }
            .layers_collapsed_onto_a_shared_reference()
        }

        fn layers_taken_off(borrow: Borrow, parameter: Option<&Type>) -> usize {
            TypedArgument {
                value: Self::literal(Type::shared(Type::shared(Type::bool()))),
                borrow,
            }
            .layers_taken_off_for(parameter)
        }

        fn literal(ty: Type) -> TypedExpr {
            Self::typed(
                TypedExprKind::Leaf(TypedLeaf::Literal(Literal::Bool(true))),
                ty,
            )
        }

        fn local() -> TypedExpr {
            let binding = BindingId::from_index(0);
            Self::typed(
                TypedExprKind::Leaf(TypedLeaf::Local(binding)),
                Type::str_ref(),
            )
        }

        fn field_of(owner: TypedExpr) -> TypedExpr {
            let label = FieldLabel {
                name: "label".into(),
                span: Self::span(),
                spelling: FieldSpelling::Keyword,
            };
            let read = TypedStructExpr::Field(Box::new(owner), label);
            Self::typed(
                TypedExprKind::Struct(read),
                Type::shared(Type::Primitive(PrimitiveType::String)),
            )
        }

        fn typed(kind: TypedExprKind, ty: Type) -> TypedExpr {
            TypedExpr {
                kind,
                ty,
                span: Self::span(),
            }
        }

        fn span() -> Span {
            Span::new(SourceId::new(0), 0..0)
        }
    }

    #[test]
    fn a_field_of_a_local_passed_through_to_a_mut_parameter_lends_its_place() {
        let value = ArgumentFixture::field_of(ArgumentFixture::local());
        let borrow = Borrow::Passthrough;
        assert!(TypedArgument { value, borrow }.lends_field_place_to(Some(ParamMode::Mut)));
    }

    #[test]
    fn a_field_of_a_local_borrowed_mutably_lends_its_place() {
        let value = ArgumentFixture::field_of(ArgumentFixture::local());
        let borrow = Borrow::Mutable;
        assert!(TypedArgument { value, borrow }.lends_field_place_to(Some(ParamMode::Mut)));
    }

    #[test]
    fn a_field_of_a_local_passed_through_to_a_ref_parameter_lends_no_place() {
        let value = ArgumentFixture::field_of(ArgumentFixture::local());
        let borrow = Borrow::Passthrough;
        assert!(!TypedArgument { value, borrow }.lends_field_place_to(Some(ParamMode::Ref)));
    }

    #[test]
    fn a_field_of_a_local_lent_as_a_shared_borrow_lends_no_place() {
        let value = ArgumentFixture::field_of(ArgumentFixture::local());
        let borrow = Borrow::Shared;
        assert!(!TypedArgument { value, borrow }.lends_field_place_to(Some(ParamMode::Mut)));
    }

    #[test]
    fn a_local_passed_through_lends_no_field_place() {
        let value = ArgumentFixture::local();
        let borrow = Borrow::Passthrough;
        assert!(!TypedArgument { value, borrow }.lends_field_place_to(Some(ParamMode::Mut)));
    }

    #[test]
    fn a_field_of_a_value_that_is_no_place_lends_no_place() {
        let value = ArgumentFixture::field_of(ArgumentFixture::literal(Type::str_ref()));
        let borrow = Borrow::Passthrough;
        assert!(!TypedArgument { value, borrow }.lends_field_place_to(Some(ParamMode::Mut)));
    }

    #[test]
    fn a_field_lent_mutably_takes_its_place_type() {
        let value = ArgumentFixture::field_of(ArgumentFixture::local());
        let mut argument = TypedArgument {
            value,
            borrow: Borrow::Passthrough,
        };
        argument.lend_place_mutably();
        assert_eq!(argument.borrow, Borrow::Mutable);
        assert_eq!(argument.value.ty, Type::Primitive(PrimitiveType::String));
    }

    #[test]
    fn a_value_lent_mutably_keeps_a_type_that_is_no_shared_reference() {
        let mut argument = TypedArgument {
            value: ArgumentFixture::literal(Type::Primitive(PrimitiveType::I64)),
            borrow: Borrow::Passthrough,
        };
        argument.lend_place_mutably();
        assert_eq!(argument.value.ty, Type::Primitive(PrimitiveType::I64));
    }

    #[test]
    fn a_collapse_through_shared_references_strips_its_layers() {
        let text = Type::str_ref();
        assert_eq!(
            ArgumentFixture::collapsed(Type::shared(text.clone()), 1),
            Some(1)
        );
        let twice = Type::shared(Type::shared(text));
        assert_eq!(ArgumentFixture::collapsed(twice, 2), Some(2));
    }

    #[test]
    fn a_collapse_onto_a_shared_reference_strips_mutable_layers_too() {
        let mutable_text = Type::shared(Type::mutable(Type::str_ref()));
        assert_eq!(ArgumentFixture::collapsed(mutable_text, 2), Some(2));
        let shared_text = Type::mutable(Type::shared(Type::str_ref()));
        assert_eq!(ArgumentFixture::collapsed(shared_text, 1), Some(1));
    }

    #[test]
    fn a_collapse_onto_a_mutable_reference_strips_nothing() {
        let mutable_text = Type::shared(Type::mutable(Type::str_ref()));
        assert_eq!(ArgumentFixture::collapsed(mutable_text, 1), None);
    }

    #[test]
    fn a_reference_parameter_takes_off_the_references_that_it_does_not_name() {
        let borrowed = Type::shared(Type::bool());
        let twice = Type::shared(borrowed.clone());
        let value = Type::bool();
        let as_written = |parameter| ArgumentFixture::layers_taken_off(Borrow::None, parameter);
        assert_eq!(as_written(Some(&borrowed)), 1);
        assert_eq!(as_written(Some(&twice)), 0);
        assert_eq!(as_written(Some(&value)), 0);
        assert_eq!(as_written(None), 0);
    }

    #[test]
    fn a_written_dereference_takes_off_its_own_layers() {
        let borrowed = Type::shared(Type::bool());
        for borrow in [Borrow::Deref(2), Borrow::Collapse(2)] {
            let taken_off = ArgumentFixture::layers_taken_off(borrow, Some(&borrowed));
            assert_eq!(taken_off, 2, "{borrow:?}");
        }
    }

    #[test]
    fn a_value_borrowed_for_a_reference_to_it_passes_no_reference() {
        let argument = TypedArgument {
            value: ArgumentFixture::literal(Type::bool()),
            borrow: Borrow::Shared,
        };
        assert!(!argument.passes_reference_as_is(&Type::shared(Type::bool())));
    }
}
