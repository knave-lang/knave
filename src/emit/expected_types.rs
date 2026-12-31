use super::generic_callees::GenericCallees;
use super::open_instantiation::OpenInstantiation;
use super::open_instantiations::OpenInstantiations;
use super::open_literals::OpenLiterals;
use super::slice_coercions::SliceCoercions;
use super::struct_functions::StructFunctions;
use super::type_context::TypeContext;
use super::untyped::{BareLiterals, LiteralSuffixes};
use crate::core::RustTemplate;
use crate::source::Span;
use crate::types::stated_types::LocalSources;
use crate::types::{TypedExpr, TypedProgram};

#[derive(Default)]
pub(super) struct ExpectedTypes<'a> {
    open_instantiations: OpenInstantiations,
    literal_suffixes: LiteralSuffixes,
    slice_coercions: Option<SliceCoercions<'a>>,
    struct_functions: StructFunctions,
}

impl<'a> ExpectedTypes<'a> {
    pub(super) fn of<'c>(
        program: &'a TypedProgram,
        callees: &GenericCallees<'c>,
        item: &'a TypedExpr,
    ) -> Self
    where
        'c: 'a,
    {
        let sources = LocalSources::in_function(item);
        let chosen = OpenLiterals::of(program, callees, &sources);
        let open_instantiations = OpenInstantiations::of(&sources, callees, &chosen.suffixes);
        let misread = if chosen.presume_a_type {
            let type_arguments = open_instantiations.written_type_arguments();
            BareLiterals::in_function(&sources, callees, (&chosen.suffixes, type_arguments))
                .that_rust_would_misread()
        } else {
            Vec::new()
        };
        Self {
            literal_suffixes: chosen.suffixes.with(misread),
            open_instantiations,
            slice_coercions: Some(SliceCoercions::of(program, callees.plan(), item)),
            struct_functions: StructFunctions::default(),
        }
    }

    pub(super) fn with_struct_functions(self, struct_functions: StructFunctions) -> Self {
        Self {
            struct_functions,
            ..self
        }
    }

    pub(super) fn need_function_type_at(&self, value: &TypedExpr) -> bool {
        self.struct_functions.need_type_at(value)
    }

    pub(super) fn literal_context(&self, literal: &TypedExpr, context: TypeContext) -> TypeContext {
        if self.literal_suffixes.contain(literal) {
            TypeContext::Unknown
        } else {
            context
        }
    }

    pub(super) fn open_instantiation(&self, function: Span) -> Option<&OpenInstantiation> {
        self.open_instantiations.of_function(function)
    }

    pub(super) fn array_template(
        &self,
        template: &RustTemplate,
        call: Span,
    ) -> Option<RustTemplate> {
        self.slice_coercions.as_ref()?.template(template, call)
    }
}

#[cfg(test)]
mod tests {
    use super::ExpectedTypes;
    use crate::core::Literal;
    use crate::emit::generic_callees::GenericCallees;
    use crate::emit::test_program::TestProgram;
    use crate::types::{TypedExpr, TypedExprKind, TypedLeaf};

    struct SuffixesFixture {
        program: TestProgram,
    }

    impl SuffixesFixture {
        const SOURCE: &str = r#"
            (deftrait grows (rust "Grows")
              (where () (with i32 int))
              (where () (with i32 u8)))
            (deftrait moves (rust "Moves")
              (where () (with int int))
              (where () (with int u8)))
            (deftrait packs (rust "Packs")
              (where (a) (with (option a) u8)))
            (deftrait lifts (rust "Lifts")
              (where () (with string u8))
              (where () (with int int)))
            (deftrait chains (rust "Chains")
              (where () (with i32 int))
              (where () (with int u8))
              (where () (with u8 i32)))
            (deftrait links (rust "Links")
              (where () (with i32 int))
              (where () (with int int))
              (where () (with u8 int)))
            (deftrait holds (rust "Holds")
              (where () (with int (option int))))
            (deftrait shrinks (rust "Shrinks")
              (where () (with i32 int)))
            (deftrait doubles (rust "Doubles")
              (where () (with i32 i32))
              (where () (with int int)))

            (deftrait joins (rust "Joins")
              (where () (with int int))
              (where () (with u8 int))
              (where () (with u8 u8)))

            (deftrait shape (area (fn ((ref self)) int)))
            (defstruct square :side int)
            (impl shape square (area (tile) (:side tile)))

            (type grown? (where ((a (grows step)) step) (fn (a step) bool)))
            (defn grown? (size step) true)
            (type moved? (where ((a (moves step)) step) (fn (a step) bool)))
            (defn moved? (size step) true)
            (type joined? (where ((a (joins step)) step) (fn (a step) bool)))
            (defn joined? (size step) true)
            (type packed? (where ((a (packs step)) step) (fn (a step) bool)))
            (defn packed? (size step) true)
            (type lifted? (where ((a (lifts step)) step) (fn ((ref a) step) bool)))
            (defn lifted? (size step) true)
            (type chained?
              (where ((b (chains c)) (a (chains b)) c) (fn (a b c) bool)))
            (defn chained? (first second third) true)
            (def held?
              (rust "{0}.held({1})"
                (where ((a (holds (option b))) b) (fn (a (option b)) bool))))
            (def grown-by
              (rust "{0}.grown_by({1})"
                (where ((a (grows step)) step) (fn (a step) bool))))
            (type bounded? (where ((a (grows int))) (fn (a) bool)))
            (defn bounded? (size) (grown-by size 3))

            (type both (where (a) (fn (a a) (vec a))))
            (defn both (first second) (vec first second))
            (type packed (where ((a (packs step)) step) (fn (a step) a)))
            (defn packed (size step) size)
            (type linked
              (where ((b (links c)) (a (links b)) c)
                (fn (a (option b) (option c)) (option b))))
            (defn linked (first second third) second)
            (def held
              (rust "{0}.held({1})"
                (where ((a (holds (option b))) b)
                  (fn (a (option b)) (option b)))))
            (def shrunk
              (rust "{0}.shrunk()"
                (where ((a (shrinks step)) step) (fn (a) (option step)))))
            (def widened
              (rust "{0}.widened()"
                (where ((a (grows step)) step) (fn (a) (option step)))))
            (type raised (where ((a number)) (fn ((option a)) a)))
            (defn raised (total) (+ (unwrap-or total 2) 1))

            (defn beside-two-rows () (grown? (the i32 2) 3))
            (defn beside-rows-of-unequal-numbers () (moved? (len "fig") 3))
            (type small (fn () u8))
            (defn small () 2)
            (defn on-each-side-of-one-type ()
              (println (joined? (len "fig") 3) (joined? 4 (len "fig"))))
            (defn beside-two-types ()
              (println (joined? (len "fig") 3) (joined? (small) 4)))
            (defn beside-a-row-with-a-type-parameter ()
              (packed? (some 3) (the u8 4)))
            (defn beside-one-row-of-a-number () (lifted? (ref 3) 4))
            (defn beside-a-chain-of-rows () (chained? (the i32 2) 3 (the u8 4)))
            (defn beside-a-row-of-a-nested-type () (held? 3 (some 4)))
            (defn beside-an-untyped-method ()
              (the bool ((rust "{0}.matches({1})" _) (pair 1 2) (len "fig"))))

            (defn result-of-a-row-with-a-type-parameter (ready)
              (len (both none (packed (if ready none (some 3)) (the u8 4)))))
            (defn result-of-a-chain-of-rows (ready)
              (len (both none
                         (linked (the i32 2)
                                 (if ready (some 3) none)
                                 (if ready (some 4) none)))))
            (defn result-of-a-row-of-a-nested-type (ready)
              (len (both none (held (len "fig") (if ready (some 4) none)))))
            (defn result-of-an-unnamed-template (ready)
              (len (both none
                         ((rust "{0}.held({1})"
                            (where ((a (holds (option b))) b)
                              (fn (a (option b)) (option b))))
                          (len "fig")
                          (if ready (some 4) none)))))
            (type doubled
              (where ((a (doubles step)) step)
                (fn (a step) (option (option (pair a step))))))
            (defn doubled (size step) (some (some (pair size step))))
            (defn result-of-rows-that-a-suffix-decides ()
              (some (println (len (vec (try (doubled 3 4)))))))
            (defn given-to-a-called-closure (tile)
              ((fn ((shape (ref (box shape))) (count int))
                 (println count (area shape)))
               (ref tile)
               3))
            (type given-to-a-method (fn (string) bool))
            (defn given-to-a-method (name)
              (the bool ((rust "{0}.matches({1})" _)
                         (let (size (len "fig")) (println size) name)
                         3)))
            (type put-into-a-map
              (fn ((hash-map string (option int))) (hash-map string (option int))))
            (defn put-into-a-map (counts)
              (assoc (let (size (len "fig")) (println size) counts)
                     (str "a")
                     (some 3)))
            (defn type-argument-that-a-row-fixes ()
              (println (+ (the int 1) (raised (shrunk (the i32 2))))))
            (defn type-argument-that-two-rows-leave-open ()
              (println (+ (the int 1) (raised (widened (the i32 2))))))

            (defn main ()
              (println (beside-two-rows))
              (println (beside-rows-of-unequal-numbers))
              (on-each-side-of-one-type)
              (beside-two-types)
              (println (beside-a-row-with-a-type-parameter))
              (println (beside-one-row-of-a-number))
              (println (beside-a-chain-of-rows))
              (println (beside-a-row-of-a-nested-type))
              (println (beside-an-untyped-method))
              (println (bounded? (the i32 2)))
              (println (result-of-a-row-with-a-type-parameter true))
              (println (result-of-a-chain-of-rows true))
              (println (result-of-a-row-of-a-nested-type true))
              (println (result-of-an-unnamed-template true))
              (prn (result-of-rows-that-a-suffix-decides))
              (given-to-a-called-closure (box (->square 2)))
              (println (given-to-a-method (str "a")))
              (println (len (put-into-a-map (hash-map))))
              (type-argument-that-a-row-fixes)
              (type-argument-that-two-rows-leave-open))"#;

        fn new() -> Self {
            Self {
                program: TestProgram::new(Self::SOURCE),
            }
        }

        fn suffixed_literals(&self, function: &str) -> Vec<&str> {
            let item = self.program.definition_value(function);
            self.expected_types(item, |expected| {
                (Self::expressions(item).into_iter())
                    .filter(|expr| {
                        Self::is_a_number(expr) && expected.literal_suffixes.contain(expr)
                    })
                    .map(|literal| self.program.text(literal))
                    .collect()
            })
        }

        fn writes_a_type_argument(&self, function: &str) -> bool {
            let item = self.program.definition_value(function);
            self.expected_types(item, |expected| {
                (Self::expressions(item).into_iter())
                    .any(|expr| expected.open_instantiation(expr.span).is_some())
            })
        }

        fn expected_types<T>(&self, item: &TypedExpr, read: impl FnOnce(&ExpectedTypes) -> T) -> T {
            let plan = self.program.plan();
            let program = self.program.program();
            let callees = GenericCallees::new(program, &plan);
            read(&ExpectedTypes::of(program, &callees, item))
        }

        fn is_a_number(expr: &TypedExpr) -> bool {
            matches!(
                &expr.kind,
                TypedExprKind::Leaf(TypedLeaf::Literal(Literal::Number(_)))
            )
        }

        fn expressions(expr: &TypedExpr) -> Vec<&TypedExpr> {
            let within = expr.children().into_iter().flat_map(Self::expressions);
            std::iter::once(expr).chain(within).collect()
        }
    }

    #[test]
    fn a_literal_takes_a_suffix_where_no_single_row_types_it() {
        let suffixes = SuffixesFixture::new();
        assert_eq!(suffixes.suffixed_literals("beside-two-rows"), ["3"]);
        assert_eq!(
            suffixes.suffixed_literals("beside-rows-of-unequal-numbers"),
            ["3"]
        );
        assert_eq!(
            suffixes.suffixed_literals("beside-a-row-with-a-type-parameter"),
            ["3"]
        );
        assert_eq!(
            suffixes.suffixed_literals("beside-an-untyped-method"),
            ["1", "2"]
        );
    }

    #[test]
    fn each_call_of_one_function_decides_the_suffix_of_its_literal() {
        let suffixes = SuffixesFixture::new();
        assert_eq!(
            suffixes.suffixed_literals("on-each-side-of-one-type"),
            ["4"]
        );
        assert_eq!(suffixes.suffixed_literals("beside-two-types"), ["4"]);
    }

    #[test]
    fn a_literal_that_a_row_types_takes_no_suffix() {
        let suffixes = SuffixesFixture::new();
        assert_eq!(
            suffixes.suffixed_literals("beside-one-row-of-a-number"),
            ["3"]
        );
        assert_eq!(suffixes.suffixed_literals("beside-a-chain-of-rows"), ["4"]);
        assert_eq!(
            suffixes.suffixed_literals("beside-a-row-of-a-nested-type"),
            ["4"]
        );
        assert!(suffixes.suffixed_literals("bounded?").is_empty());
    }

    #[test]
    fn a_row_types_a_literal_in_the_result_of_its_call() {
        let suffixes = SuffixesFixture::new();
        assert_eq!(
            suffixes.suffixed_literals("result-of-a-row-with-a-type-parameter"),
            ["3"]
        );
        for typed_by_a_row in [
            "result-of-a-chain-of-rows",
            "result-of-a-row-of-a-nested-type",
            "result-of-an-unnamed-template",
        ] {
            assert!(suffixes.suffixed_literals(typed_by_a_row).is_empty());
        }
    }

    #[test]
    fn the_suffix_of_one_literal_decides_the_row_that_types_another() {
        let suffixes = SuffixesFixture::new();
        assert_eq!(
            suffixes.suffixed_literals("result-of-rows-that-a-suffix-decides"),
            ["3"]
        );
    }

    #[test]
    fn a_closure_called_in_place_types_the_literals_given_to_it() {
        let suffixes = SuffixesFixture::new();
        assert!(
            suffixes
                .suffixed_literals("given-to-a-called-closure")
                .is_empty()
        );
    }

    #[test]
    fn the_result_of_a_block_types_the_literals_beside_it() {
        let suffixes = SuffixesFixture::new();
        assert!(suffixes.suffixed_literals("given-to-a-method").is_empty());
        assert!(suffixes.suffixed_literals("put-into-a-map").is_empty());
    }

    #[test]
    fn a_row_types_the_argument_of_a_generic_function() {
        let suffixes = SuffixesFixture::new();
        assert!(suffixes.writes_a_type_argument("type-argument-that-two-rows-leave-open"));
        assert!(!suffixes.writes_a_type_argument("type-argument-that-a-row-fixes"));
    }
}
