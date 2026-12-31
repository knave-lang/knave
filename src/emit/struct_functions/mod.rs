mod assemblies;
mod assembly;
mod assembly_form;
mod expected_type_search;
mod field_sources;
mod function_places;
mod opaque_functions;
mod opaque_passage;
mod settled_functions;
mod sharing_structs;
mod untyped_locals;
mod untyped_positions;

pub(super) use assemblies::Assemblies;
pub(super) use opaque_functions::OpaqueFunctions;
pub(super) use sharing_structs::SharingStructs;

use rustc_hash::FxHashSet;

use super::type_position::TypePosition;
use crate::types::{TypedDefinition, TypedExpr};
use expected_type_search::ExpectedTypeSearch;

#[derive(Default)]
pub(super) struct StructFunctions {
    cast: FxHashSet<*const TypedExpr>,
}

impl StructFunctions {
    pub(super) fn of(
        assemblies: Assemblies,
        definition: &TypedDefinition,
        result_position: TypePosition,
    ) -> Self {
        if !assemblies.may_share_functions() {
            return Self::default();
        }
        Self {
            cast: ExpectedTypeSearch::new(assemblies, definition)
                .functions_to_cast(result_position),
        }
    }

    pub(super) fn need_type_at(&self, value: &TypedExpr) -> bool {
        self.cast.contains(&std::ptr::from_ref(value))
    }
}

#[cfg(test)]
mod tests {
    use super::{Assemblies, SharingStructs, StructFunctions, TypePosition};
    use crate::emit::test_program::TestProgram;

    struct StructFunctionsFixture {
        program: TestProgram,
    }

    impl StructFunctionsFixture {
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
            (def in-an-inner-tuple
              (rust \"(({0}, 1_i64), {1})\"
                (where (a) (fn (a int) (pair (pair a int) int)))))
            (defn returned-in-an-inner-tuple ()
              (in-an-inner-tuple (fn () (->duo seven eight)) 1))
            (defn main ())";

        fn new() -> Self {
            Self {
                program: TestProgram::new(Self::SOURCE),
            }
        }

        fn casts_in(&self, function: &str) -> usize {
            let plan = self.program.plan();
            let program = self.program.program();
            let sharing_structs = SharingStructs::among(program.declarations.types().structs());
            let assemblies = Assemblies::new(program, &plan, &sharing_structs);
            let definition = self.program.definition(function);
            StructFunctions::of(assemblies, definition, TypePosition::StaticResult)
                .cast
                .len()
        }
    }

    #[test]
    fn two_functions_in_two_fields_need_one_cast() {
        assert_eq!(StructFunctionsFixture::new().casts_in("two-functions"), 1);
    }

    #[test]
    fn a_function_beside_a_capturing_closure_needs_no_cast() {
        assert_eq!(
            StructFunctionsFixture::new().casts_in("beside-a-capture"),
            0
        );
    }

    #[test]
    fn a_function_that_returns_a_function_needs_no_cast() {
        let casts = StructFunctionsFixture::new().casts_in("functions-that-return-functions");
        assert_eq!(casts, 0);
    }

    #[test]
    fn a_closure_returned_in_an_inner_tuple_needs_no_cast() {
        let casts = StructFunctionsFixture::new().casts_in("returned-in-an-inner-tuple");
        assert_eq!(casts, 0);
    }

    #[test]
    fn two_functions_in_one_field_need_no_cast() {
        assert_eq!(StructFunctionsFixture::new().casts_in("one-field"), 0);
    }
}
