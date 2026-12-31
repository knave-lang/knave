use crate::types::{
    CopyRules, GenericId, MentionedGenerics, ParameterBounds, PreludeBindings, Type, TypedProgram,
};

pub struct OwnedCopies<'p> {
    copy: CopyRules<'p>,
    bounds: ParameterBounds<'p>,
    prelude: PreludeBindings<'p>,
}

impl<'p> OwnedCopies<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            copy: CopyRules::new(&program.declarations, &program.generics),
            bounds: ParameterBounds::new(program),
            prelude: PreludeBindings::new(program),
        }
    }

    pub fn may_move(&self, value: &Type) -> bool {
        self.copy.is_copy(value)
            && (MentionedGenerics::of(value).ids().iter())
                .all(|parameter| self.has_only_prelude_bounds(*parameter))
    }

    fn has_only_prelude_bounds(&self, parameter: GenericId) -> bool {
        (self.bounds.of(parameter)).all(|bound| self.prelude.include(bound.binding))
    }
}

#[cfg(test)]
mod tests {
    use super::OwnedCopies;
    use crate::typed_fixtures::TypedProgramFixture;

    struct HeldValue;

    impl HeldValue {
        fn may_move(bounds: &str, value_type: &str) -> bool {
            let typed = TypedProgramFixture::new(&format!(
                r#"(deftrait calm (rust "std::panic::RefUnwindSafe") int)
                   (deftrait sized (size (fn ((ref self)) int)))
                   (defstruct (tag item) :item item :n int)
                   (derive tag copy clone)
                   (type hold (where ((a {bounds})) (fn ({value_type} (ref a)) unit)))
                   (defn hold (value other) (do))
                   (defn main ())"#
            ));
            let hold = &typed.definition_value("hold").ty;
            let held = &hold.parameters().expect("the definition is a function")[0];
            OwnedCopies::new(typed.program()).may_move(held)
        }

        fn assert_each(expected: bool, values: &[(&str, &str)]) {
            for (bounds, value_type) in values {
                let may_move = Self::may_move(bounds, value_type);
                assert_eq!(may_move, expected, "{bounds} {value_type}");
            }
        }
    }

    #[test]
    fn a_copy_type_parameter_with_only_prelude_bounds_may_move() {
        HeldValue::assert_each(
            true,
            &[
                ("copy", "a"),
                ("copy ord", "a"),
                ("number", "a"),
                ("copy", "(option (tag a))"),
            ],
        );
    }

    #[test]
    fn a_type_parameter_with_a_bound_of_the_program_may_not_move() {
        HeldValue::assert_each(
            false,
            &[
                ("calm copy", "a"),
                ("copy calm", "a"),
                ("copy sized", "a"),
                ("copy calm", "(option (tag a))"),
            ],
        );
    }

    #[test]
    fn a_type_without_the_bounded_parameter_may_move() {
        HeldValue::assert_each(true, &[("copy calm", "int"), ("copy calm", "(tag int)")]);
    }

    #[test]
    fn a_value_that_is_not_copy_may_not_move() {
        HeldValue::assert_each(false, &[("copy", "string"), ("ord", "a")]);
    }
}
