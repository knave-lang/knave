use super::{AnnotationLowering, ChildTyping, CopyDemands, ExpectedChildTyping, NamedResults};
use crate::core::{Binder, Expr};
use crate::diagnostic::Diagnostic;
use crate::types::expectation::Expectation;
use crate::types::problems::MismatchContext;
use crate::types::typed::{TypedBinder, TypedBodyItem};
use crate::types::written_parameters::WrittenExtent;

pub(in crate::types) struct LocalBinding<'e> {
    binder: &'e Binder,
    value: &'e Expr,
}

impl<'e> LocalBinding<'e> {
    pub(in crate::types) fn new(binder: &'e Binder, value: &'e Expr) -> Self {
        Self { binder, value }
    }

    pub(in crate::types) fn bind<C>(&self, context: &mut C) -> Result<TypedBodyItem, Diagnostic>
    where
        C: ChildTyping + ExpectedChildTyping + AnnotationLowering + NamedResults + CopyDemands,
    {
        let enclosing = context.enclosing_macro_scope();
        let (value, ty) = match &self.binder.annotation {
            Some(annotation) => {
                let ty = context.lower_annotation(annotation)?;
                let annotation_context = MismatchContext::Annotation {
                    annotation: annotation.span(),
                };
                let expectation =
                    Expectation::new(&ty, annotation_context).with_extent(self.written_extent());
                (context.type_child_against(self.value, expectation)?, ty)
            }
            None => {
                let value = context.type_child(self.value)?;
                let ty = value.ty.clone();
                (value, ty)
            }
        };
        let settled = enclosing.and_then(|enclosing| context.settled_result(&ty, &enclosing));
        let name_type = settled.unwrap_or_else(|| ty.clone());
        context.bind_local(
            self.binder.binding,
            name_type.clone(),
            self.written_extent(),
        );
        context.require_copy_when_copied_again(self.binder.binding, &name_type);
        let binder = TypedBinder {
            binding: self.binder.binding,
            ty,
            span: self.binder.span,
            annotated: self.binder.annotation.is_some(),
            written_view: false,
            bound_by: self.value.passing_expansion(),
        };
        Ok(TypedBodyItem::Let(binder, value))
    }

    fn written_extent(&self) -> WrittenExtent {
        (self.binder.annotation.as_ref()).map_or(WrittenExtent::Nowhere, WrittenExtent::of_text)
    }
}

#[cfg(test)]
mod tests {
    use super::LocalBinding;
    use crate::core::{Literal, PrimitiveType};
    use crate::types::forms::body_fixture::BodyFixture;
    use crate::types::forms::form_fixtures::FormFixtures;
    use crate::types::ty::Type;
    use crate::types::typed::TypedBodyItem;
    use crate::types::written_parameters::WrittenExtent;

    struct LetFixture;

    impl LetFixture {
        fn bind(annotation: Option<PrimitiveType>, fixture: &mut BodyFixture) -> TypedBodyItem {
            let binder = BodyFixture::binder(annotation);
            let value = FormFixtures::leaf(Literal::Bool(true));
            LocalBinding::new(&binder, &value)
                .bind(fixture)
                .unwrap_or_else(|_| panic!("the fixture types every value"))
        }
    }

    #[test]
    fn an_annotated_let_fits_its_value_to_the_annotation() {
        let mut fixture = BodyFixture::default();
        LetFixture::bind(Some(PrimitiveType::I64), &mut fixture);
        assert_eq!(fixture.fitted, [Type::Primitive(PrimitiveType::I64)]);
    }

    #[test]
    fn an_annotated_let_binds_the_annotation_type() {
        let mut fixture = BodyFixture::default();
        LetFixture::bind(Some(PrimitiveType::I64), &mut fixture);
        assert_eq!(
            fixture.bound,
            [(BodyFixture::LOCAL, Type::Primitive(PrimitiveType::I64))]
        );
    }

    #[test]
    fn an_unannotated_let_binds_its_value_type() {
        let mut fixture = BodyFixture::default();
        LetFixture::bind(None, &mut fixture);
        assert_eq!(fixture.bound, [(BodyFixture::LOCAL, Type::bool())]);
    }

    #[test]
    fn a_let_records_whether_it_was_annotated() {
        let item = LetFixture::bind(Some(PrimitiveType::I64), &mut BodyFixture::default());
        assert!(matches!(item, TypedBodyItem::Let(binder, _) if binder.annotated));
    }

    #[test]
    fn an_annotated_let_has_a_written_type() {
        let mut fixture = BodyFixture::default();
        LetFixture::bind(Some(PrimitiveType::I64), &mut fixture);
        let written = (BodyFixture::LOCAL, WrittenExtent::Whole);
        assert_eq!(fixture.written, [written]);
    }

    #[test]
    fn an_unannotated_let_has_no_written_type() {
        let mut fixture = BodyFixture::default();
        LetFixture::bind(None, &mut fixture);
        let unwritten = (BodyFixture::LOCAL, WrittenExtent::Nowhere);
        assert_eq!(fixture.written, [unwritten]);
    }

    #[test]
    fn only_a_let_that_must_copy_requires_copy() {
        let mut moved = BodyFixture::default();
        LetFixture::bind(None, &mut moved);
        let mut copied = BodyFixture {
            copied: Some(BodyFixture::LOCAL),
            ..BodyFixture::default()
        };
        LetFixture::bind(None, &mut copied);
        assert_eq!([moved.copies, copied.copies], [vec![], vec![Type::bool()]]);
    }
}
