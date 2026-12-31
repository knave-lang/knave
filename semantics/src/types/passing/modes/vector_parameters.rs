use crate::core::BindingId;
use crate::types::declarations::GenericRegistry;
use crate::types::rust_types::RustTypeTable;
use crate::types::ty::Type;
use crate::types::typed::{TypedBinder, TypedDefinition, TypedLambda};
use crate::types::unification::Unifier;

pub(in crate::types) struct VectorParameters<'a> {
    rust_types: &'a RustTypeTable,
    generics: &'a GenericRegistry,
    unifier: &'a Unifier,
}

impl<'a> VectorParameters<'a> {
    pub(in crate::types) fn new(
        rust_types: &'a RustTypeTable,
        generics: &'a GenericRegistry,
        unifier: &'a Unifier,
    ) -> Self {
        Self {
            rust_types,
            generics,
            unifier,
        }
    }

    pub(in crate::types) fn function_inferring_a_mode<'d>(
        &self,
        definition: &'d TypedDefinition,
    ) -> Option<(BindingId, &'d TypedLambda)> {
        let lambda = definition.value.lambda_value()?;
        let mut parameters = lambda.params.iter();
        parameters
            .any(|parameter| self.has_inferred_mode(parameter))
            .then_some((definition.binding, lambda))
    }

    pub(in crate::types) fn may_be_a_vector(&self, ty: &Type) -> bool {
        match self.unifier.resolve(ty) {
            Type::Var(open) => self.unifier.literal_kind(open).is_none(),
            Type::Generic(generic) => !self.generics.origins().is_literal(generic),
            Type::Named(binding, _) => self.rust_types.is_vector(binding),
            _ => false,
        }
    }

    fn has_inferred_mode(&self, parameter: &TypedBinder) -> bool {
        !parameter.annotated && self.may_be_a_vector(&parameter.ty)
    }
}

#[cfg(test)]
mod tests {
    use super::VectorParameters;
    use crate::typed_fixtures::TypedSource;
    use crate::types::TypedProgram;
    use crate::types::declarations::GenericRegistry;
    use crate::types::literal_kind::LiteralKind;
    use crate::types::rust_types::RustTypeTable;
    use crate::types::ty::Type;
    use crate::types::unification::Unifier;

    struct ParametersFixture {
        program: TypedProgram,
    }

    impl ParametersFixture {
        fn new(text: &str) -> Self {
            let program = TypedSource::expand(text).typed();
            Self { program }
        }

        fn infers_a_mode(&self, name: &str) -> bool {
            let unifier = Unifier::default();
            let rust_types = self.program.declarations.types().rust_types();
            let generics = GenericRegistry::default();
            let vectors = VectorParameters::new(rust_types, &generics, &unifier);
            let modules = self.program.modules.iter();
            modules
                .flat_map(|module| &module.definitions)
                .filter(|definition| self.program.bindings.get(definition.binding).name() == name)
                .any(|definition| vectors.function_inferring_a_mode(definition).is_some())
        }
    }

    struct OpenTypesFixture {
        rust_types: RustTypeTable,
        generics: GenericRegistry,
        unifier: Unifier,
    }

    impl OpenTypesFixture {
        fn new(unifier: Unifier) -> Self {
            Self {
                rust_types: RustTypeTable::default(),
                generics: GenericRegistry::default(),
                unifier,
            }
        }

        fn may_be_a_vector(&self, ty: &Type) -> bool {
            VectorParameters::new(&self.rust_types, &self.generics, &self.unifier)
                .may_be_a_vector(ty)
        }
    }

    #[test]
    fn an_unwritten_vector_parameter_has_an_inferred_mode() {
        let fixture = ParametersFixture::new("(defn probe (years) (push! years 1))");
        assert!(fixture.infers_a_mode("probe"));
    }

    #[test]
    fn an_unwritten_parameter_of_any_type_has_an_inferred_mode() {
        let fixture = ParametersFixture::new("(defn probe (kept) (println 1))");
        assert!(fixture.infers_a_mode("probe"));
    }

    #[test]
    fn an_unwritten_parameter_that_is_no_vector_has_no_vector_mode() {
        let fixture = ParametersFixture::new("(defn probe (year) (println (+ year (the int 1))))");
        assert!(!fixture.infers_a_mode("probe"));
    }

    #[test]
    fn an_unwritten_parameter_of_another_named_type_has_no_vector_mode() {
        let fixture = ParametersFixture::new(
            "(use kernel new)\n(defstruct log :size int)\n(defn probe (log) (= (the (ref log) log) (new log (:size 1))))",
        );
        assert!(!fixture.infers_a_mode("probe"));
    }

    #[test]
    fn a_written_vector_parameter_has_no_inferred_mode() {
        let fixture = ParametersFixture::new("(defn probe ((years (vec int))) (len years))");
        assert!(!fixture.infers_a_mode("probe"));
    }

    #[test]
    fn a_type_variable_may_be_a_vector() {
        let mut unifier = Unifier::default();
        let open = unifier.fresh();
        let vectors = OpenTypesFixture::new(unifier);
        assert!(vectors.may_be_a_vector(&open));
        assert!(!vectors.may_be_a_vector(&Type::bool()));
    }

    #[test]
    fn the_open_type_of_a_number_literal_is_no_vector() {
        let mut unifier = Unifier::default();
        let literal = unifier.fresh_literal(LiteralKind::Integer);
        assert!(!OpenTypesFixture::new(unifier).may_be_a_vector(&literal));
    }

    #[test]
    fn a_type_parameter_may_be_a_vector() {
        let mut fixture = OpenTypesFixture::new(Unifier::default());
        let item = fixture.generics.declare("item", Vec::new()).id;
        assert!(fixture.may_be_a_vector(&Type::Generic(item)));
    }

    #[test]
    fn the_type_parameter_of_a_number_literal_is_no_vector() {
        let mut fixture = OpenTypesFixture::new(Unifier::default());
        let year = fixture.generics.declare("year", Vec::new()).id;
        fixture
            .generics
            .origins_mut()
            .mark_literal(year, LiteralKind::Integer);
        assert!(!fixture.may_be_a_vector(&Type::Generic(year)));
    }
}
