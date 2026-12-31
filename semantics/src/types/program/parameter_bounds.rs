use crate::types::{Bound, GenericId, TypedProgram};

#[derive(Clone, Copy)]
pub struct ParameterBounds<'p> {
    program: &'p TypedProgram,
}

impl<'p> ParameterBounds<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn of(&self, parameter: GenericId) -> impl Iterator<Item = &'p Bound> + use<'p> {
        let declared = self.program.generics.get(&parameter);
        let implied = self.program.implied_bounds.get(&parameter);
        (declared.into_iter().flat_map(|param| &param.bounds)).chain(implied.into_iter().flatten())
    }
}

#[cfg(test)]
mod tests {
    use super::ParameterBounds;
    use crate::typed_fixtures::TypedProgramFixture;

    struct BoundsFixture;

    impl BoundsFixture {
        fn names(source: &str) -> Vec<String> {
            let typed = TypedProgramFixture::new(&format!("{source}\n(defn main ())"));
            let program = typed.program();
            let parameter = typed.definition("held").scheme.params[0].id;
            (ParameterBounds::new(program).of(parameter))
                .map(|bound| program.bindings.get(bound.binding).name().to_string())
                .collect()
        }
    }

    #[test]
    fn a_written_bound_is_a_bound_of_its_parameter() {
        let written = "(type held (where ((a ord)) (fn (a) a)))\n(defn held (value) value)";
        assert_eq!(BoundsFixture::names(written), ["ord"]);
    }

    #[test]
    fn a_bound_that_a_body_implies_is_a_bound_of_its_parameter() {
        let implied = "(defn held (value other) (< value other))";
        assert_eq!(BoundsFixture::names(implied), ["partial-ord"]);
    }

    #[test]
    fn a_parameter_with_no_bound_has_none() {
        assert!(BoundsFixture::names("(defn held (value) value)").is_empty());
    }
}
