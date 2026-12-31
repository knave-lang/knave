use rustc_hash::FxHashSet;

use crate::core::ModuleId;
use crate::modules::ModuleSources;
use crate::types::{Bound, CopyRules, GenericId, MentionedGenerics, Type, TypedProgram};

pub struct OwnedCopies<'p> {
    program: &'p TypedProgram,
    copy: CopyRules<'p>,
    prelude_modules: FxHashSet<ModuleId>,
}

impl<'p> OwnedCopies<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            copy: CopyRules::new(&program.declarations, &program.generics),
            prelude_modules: (program.modules.iter())
                .filter(|module| ModuleSources::is_prelude(&module.path))
                .map(|module| module.id)
                .collect(),
        }
    }

    pub fn may_move(&self, value: &Type) -> bool {
        self.copy.is_copy(value)
            && (MentionedGenerics::of(value).ids().iter())
                .all(|parameter| self.has_only_prelude_bounds(*parameter))
    }

    fn has_only_prelude_bounds(&self, parameter: GenericId) -> bool {
        (self.bounds_of(parameter)).all(|bound| self.is_of_the_prelude(bound))
    }

    fn bounds_of(&self, parameter: GenericId) -> impl Iterator<Item = &'p Bound> {
        let declared = self.program.generics.get(&parameter);
        let implied = self.program.implied_bounds.get(&parameter);
        (declared.into_iter().flat_map(|param| &param.bounds)).chain(implied.into_iter().flatten())
    }

    fn is_of_the_prelude(&self, bound: &Bound) -> bool {
        let bound_trait = self.program.bindings.get(bound.binding).kind();
        (bound_trait.defining_module()).is_some_and(|module| self.prelude_modules.contains(&module))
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
