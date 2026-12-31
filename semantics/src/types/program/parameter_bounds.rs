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
    fn an_inferred_bound_is_a_bound_of_its_parameter() {
        let inferred = "(defn held (value other) (< value other))";
        assert_eq!(BoundsFixture::names(inferred), ["partial-ord"]);
    }

    #[test]
    fn a_bound_that_a_written_bound_implies_is_a_bound_of_its_parameter() {
        let implied = r#"
            (deftrait calm (rust "std::panic::RefUnwindSafe")
              i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize f32 f64)
            (def check-calm (rust "()" (where ((a calm)) (fn ((ref a)) unit))))
            (type held (where ((a number)) (fn ((ref a)) unit)))
            (defn held (value) (check-calm value))"#;
        assert_eq!(BoundsFixture::names(implied), ["number", "calm"]);
    }

    #[test]
    fn a_parameter_with_no_bound_has_none() {
        assert!(BoundsFixture::names("(defn held (value) value)").is_empty());
    }
}
