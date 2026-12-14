use super::type_declarations::TypeDeclarations;
use crate::core::BindingId;
use crate::diagnostic::FallbackHelp;
use crate::source::Span;
use crate::types::ty::Type;
use crate::types::view_coercion::ViewCoercion;

#[derive(Clone, Copy)]
pub(in crate::types) struct DeclaredTypes<'a> {
    types: &'a TypeDeclarations,
}

impl<'a> DeclaredTypes<'a> {
    pub(in crate::types) fn new(types: &'a TypeDeclarations) -> Self {
        Self { types }
    }

    pub(in crate::types) fn field_type(
        &self,
        owner: BindingId,
        label: &str,
        arguments: &[Type],
    ) -> Option<Type> {
        self.types
            .structs
            .get(owner)
            .and_then(|definition| definition.instantiated_field(label, arguments))
    }

    pub(in crate::types) fn declares_type(&self, candidate: &Type) -> bool {
        matches!(candidate, Type::Named(binding, _)
            if self.is_struct(*binding) || self.types.enums.get(*binding).is_some())
    }

    pub(in crate::types) fn is_struct(&self, binding: BindingId) -> bool {
        self.types.structs.get(binding).is_some()
    }

    pub(in crate::types) fn mismatch_help(
        &self,
        expected: &Type,
        found: &Type,
        value: Span,
    ) -> Option<FallbackHelp> {
        self.types.mismatch_helps.help(expected, found, value)
    }

    pub(in crate::types) fn is_held_as_view(&self, candidate: &Type) -> bool {
        match candidate {
            Type::Named(binding, _) => self.types.rust_types.is_slice(*binding),
            _ => candidate.is_held_as_view(),
        }
    }

    pub(in crate::types) fn viewed_items(
        &self,
        coercion: ViewCoercion,
    ) -> Option<Vec<(Type, Type)>> {
        coercion.viewed_items(&self.types.rust_types)
    }
}

#[cfg(test)]
mod tests {
    use crate::core::PrimitiveType;
    use crate::types::Type;
    use crate::types::declarations::DeclarationsFixture;
    use crate::types::view_coercion::ViewCoercion;

    const SOURCE: &str = "
        (struct reading (value i64))
        (enum level low high)
        (defn readings ((items (vec i64))) items)
        (defn window ((items (ref (slice u8)))) (len items))
        (defn main () (println \"Leaf\"))";

    #[test]
    fn a_declared_field_has_its_declared_type() {
        let fixture = DeclarationsFixture::new(SOURCE);
        let reading = fixture.type_named("reading");
        assert_eq!(
            fixture.declared_types().field_type(reading, "value", &[]),
            Some(Type::Primitive(PrimitiveType::I64))
        );
    }

    #[test]
    fn an_undeclared_field_has_no_type() {
        let fixture = DeclarationsFixture::new(SOURCE);
        let reading = fixture.type_named("reading");
        assert_eq!(
            fixture.declared_types().field_type(reading, "missing", &[]),
            None
        );
    }

    #[test]
    fn a_slice_relates_its_items_to_the_elements_of_a_vector() {
        let fixture = DeclarationsFixture::new(SOURCE);
        let slice = fixture.parameter("window").referent().clone();
        let vector = fixture.parameter("readings").referent().clone();
        assert_eq!(
            fixture
                .declared_types()
                .viewed_items(ViewCoercion::new(&slice, &vector)),
            Some(vec![(
                Type::Primitive(PrimitiveType::U8),
                Type::Primitive(PrimitiveType::I64)
            )])
        );
    }

    #[test]
    fn bare_text_is_held_as_view() {
        let fixture = DeclarationsFixture::new(SOURCE);
        assert!(
            fixture
                .declared_types()
                .is_held_as_view(&Type::Primitive(PrimitiveType::Str))
        );
    }

    #[test]
    fn a_slice_is_unsized() {
        let fixture = DeclarationsFixture::new(SOURCE);
        let slice = fixture.parameter("window").referent().clone();
        assert!(fixture.declared_types().is_held_as_view(&slice));
    }

    #[test]
    fn a_vector_is_not_held_as_view() {
        let fixture = DeclarationsFixture::new(SOURCE);
        let vector = fixture.parameter("readings").referent().clone();
        assert!(!fixture.declared_types().is_held_as_view(&vector));
    }

    #[test]
    fn a_number_is_not_held_as_view() {
        let fixture = DeclarationsFixture::new(SOURCE);
        assert!(
            !fixture
                .declared_types()
                .is_held_as_view(&Type::Primitive(PrimitiveType::I64))
        );
    }

    #[test]
    fn a_struct_is_declared_and_is_a_struct() {
        let fixture = DeclarationsFixture::new(SOURCE);
        let reading = fixture.type_named("reading");
        let declared = fixture.declared_types();
        assert!(declared.declares_type(&Type::Named(reading, Vec::new())));
        assert!(declared.is_struct(reading));
    }

    #[test]
    fn an_enum_is_declared_and_is_not_a_struct() {
        let fixture = DeclarationsFixture::new(SOURCE);
        let level = fixture.type_named("level");
        let declared = fixture.declared_types();
        assert!(declared.declares_type(&Type::Named(level, Vec::new())));
        assert!(!declared.is_struct(level));
    }

    #[test]
    fn a_rust_type_is_not_declared() {
        let fixture = DeclarationsFixture::new(SOURCE);
        let vector = fixture.parameter("readings");
        assert!(!fixture.declared_types().declares_type(&vector));
    }

    #[test]
    fn a_vector_is_not_a_box() {
        let fixture = DeclarationsFixture::new(SOURCE);
        let vector = fixture.parameter("readings");
        assert!(!fixture.types().is_box(&vector));
    }

    #[test]
    fn a_number_is_not_a_box() {
        let fixture = DeclarationsFixture::new(SOURCE);
        assert!(!fixture.types().is_box(&Type::Primitive(PrimitiveType::I64)));
    }
}
