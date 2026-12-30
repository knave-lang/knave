mod assemblies;
mod assembly;
mod assembly_form;
mod expected_type_search;
mod function_places;
mod function_source;
mod sharing_structs;
mod type_cast;
mod untyped_locals;
mod untyped_positions;

pub(super) use assemblies::Assemblies;
pub(super) use sharing_structs::SharingStructs;
pub(super) use type_cast::TypeCast;

use rustc_hash::FxHashSet;

use crate::types::{TypedDefinition, TypedExpr};
use expected_type_search::ExpectedTypeSearch;

#[derive(Default)]
pub(super) struct SharedFunctions {
    cast: FxHashSet<*const TypedExpr>,
}

impl SharedFunctions {
    pub(super) fn of(assemblies: Assemblies, definition: &TypedDefinition) -> Self {
        if !assemblies.may_share_functions() {
            return Self::default();
        }
        let expected = assemblies.emitted_type(definition);
        Self {
            cast: ExpectedTypeSearch::new(assemblies, &definition.value)
                .functions_to_cast(&expected),
        }
    }

    pub(super) fn need_type_at(&self, value: &TypedExpr) -> bool {
        self.cast.contains(&std::ptr::from_ref(value))
    }
}

#[cfg(test)]
mod tests {
    use super::{Assemblies, SharedFunctions};
    use crate::emit::generic_callees::GenericCallees;
    use crate::emit::test_program::TestProgram;

    struct SharedFunctionsFixture {
        program: TestProgram,
    }

    impl SharedFunctionsFixture {
        const SOURCE: &str = "
            (defstruct (duo a) :first a :last a)
            (defstruct (couple a) :first (option (pair a a)) :last (option a))
            (defn seven () 7)
            (defn eight () 8)
            (defn two-functions () (local held (->duo seven eight)) held)
            (defn beside-a-capture ()
              (local days 3)
              (local held (->duo seven (fn () days)))
              held)
            (defn functions-that-return-functions ()
              (local held (->duo (fn () (fn () 1)) (fn () (fn () 2))))
              held)
            (defn one-field ()
              (local held (->couple :first (some (pair seven eight)) :last none))
              held)
            (defn main ())";

        fn new() -> Self {
            Self {
                program: TestProgram::new(Self::SOURCE),
            }
        }

        fn casts_in(&self, function: &str) -> usize {
            let plan = self.program.plan();
            let program = self.program.program();
            let callees = GenericCallees::new(program, &plan);
            let assemblies = Assemblies::new(program, &callees);
            SharedFunctions::of(assemblies, self.program.definition(function))
                .cast
                .len()
        }
    }

    #[test]
    fn two_functions_in_two_fields_need_one_cast() {
        assert_eq!(SharedFunctionsFixture::new().casts_in("two-functions"), 1);
    }

    #[test]
    fn a_function_beside_a_capturing_closure_needs_no_cast() {
        assert_eq!(
            SharedFunctionsFixture::new().casts_in("beside-a-capture"),
            0
        );
    }

    #[test]
    fn a_function_that_returns_a_function_needs_no_cast() {
        let casts = SharedFunctionsFixture::new().casts_in("functions-that-return-functions");
        assert_eq!(casts, 0);
    }

    #[test]
    fn two_functions_in_one_field_need_no_cast() {
        assert_eq!(SharedFunctionsFixture::new().casts_in("one-field"), 0);
    }
}
