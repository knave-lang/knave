use super::{
    CycleDescription, DefinitionCycles, EndlessInstantiationProblems, GrowingCycle, RepeatedGrowth,
};
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::types::instantiation::{Implementations, InstantiationSearch};
use crate::types::program::ProgramDefinitions;
use crate::types::typed::TypedProgram;

pub struct EndlessInstantiationCheck<'p> {
    program: &'p TypedProgram,
    implementations: Implementations<'p>,
}

impl<'p> EndlessInstantiationCheck<'p> {
    pub fn check(program: TypedProgram) -> Result<TypedProgram, Diagnostics> {
        let Some(problem) = Self::problem_in(&program) else {
            return Ok(program);
        };
        let mut diagnostics = Diagnostics::from(problem);
        diagnostics.extend(program.warnings);
        Err(diagnostics)
    }

    fn problem_in(program: &TypedProgram) -> Option<Diagnostic> {
        let mut impls = program.declarations.traits().impls().iter();
        if impls.all(|implementation| implementation.params.is_empty()) {
            return None;
        }
        let check = EndlessInstantiationCheck::new(program);
        if DefinitionCycles::new(program, &check.implementations).are_reached_from_a_generic_impl()
        {
            check.problem()
        } else {
            None
        }
    }

    fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            implementations: Implementations::new(program),
        }
    }

    fn problem(&self) -> Option<Diagnostic> {
        let entry_function = self.program.entry_function?;
        let entry = ProgramDefinitions::new(self.program)
            .find(entry_function)
            .expect("the entry function is a definition of the program");
        let mut search = InstantiationSearch::from([entry], self.program, &self.implementations);
        let path = search.run()?;
        if !RepeatedGrowth::of(&path).is_shown() {
            return None;
        }
        let cycle = GrowingCycle::of(&path)?;
        let description = CycleDescription::new(self.program, &self.implementations);
        Some(EndlessInstantiationProblems::growing_call(
            &description.growing_call(&cycle),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::EndlessInstantiationCheck;
    use crate::typed_fixtures::TypedProgramFixture;

    struct CheckFixture;

    impl CheckFixture {
        const NESTED_WRAPS: usize = 140;

        fn reports_growing(called: &str) -> bool {
            Self::reports(&format!(
                "{}\n(defn main () (println (depth {called})))",
                Self::declarations()
            ))
        }

        fn reports_a_tag_of(value: &str) -> bool {
            Self::reports(&format!(
                "(use kernel trait)
                 (trait growing (depth (fn ((ref self)) int)))
                 (defstruct (tag a) :value a)
                 (defn copy-of (value) (clone value))
                 (impl growing (tag a) (depth (t) (depth (->tag {value}))))
                 (defn main () (println (depth (->tag 1))))"
            ))
        }

        fn reports_a_depth_of(depth: &str) -> bool {
            Self::reports(&format!(
                "(use kernel trait)
                 (trait growing (depth (fn ((ref self)) int)))
                 (defstruct (tag a) :value a)
                 (defn depth-boxed ((item (box growing))) (depth item))
                 (defn depth-of (item) (depth item))
                 (defn call-with (value f) (f value))
                 (impl growing (tag a) (depth (t) {depth}))
                 (defn main () (println (depth (->tag 1))))"
            ))
        }

        fn reports(source: &str) -> bool {
            let typed = TypedProgramFixture::new(source);
            EndlessInstantiationCheck::problem_in(typed.program()).is_some()
        }

        fn declarations() -> String {
            let nested =
                (0..Self::NESTED_WRAPS).fold("1".to_string(), |held, _| format!("(->wrap {held})"));
            format!(
                "(use kernel trait)
                 (trait growing (depth (fn ((ref self)) int)))
                 (defstruct start :size int)
                 (defstruct (wrap a) :inner a)
                 (defstruct (tag a) :value a)
                 (defstruct (twin a b) :left a :right b)
                 (impl growing int (depth (n) n))
                 (impl growing (wrap a) (depth (w) (depth (:inner w))))
                 (impl growing start (depth (s) (depth {nested})))
                 (impl growing (tag a)
                   (depth (t) (depth-again (->tag (vec (clone (:value t)))))))
                 (defn depth-again (value) (+ (restart) (depth value)))
                 (defn restart () (depth (->tag 1)))
                 (defn twice (value) (->twin (clone value) value))"
            )
        }
    }

    #[test]
    fn a_program_without_a_main_reports_nothing() {
        assert!(!CheckFixture::reports(&CheckFixture::declarations()));
    }

    #[test]
    fn a_walk_that_ends_reports_nothing() {
        assert!(!CheckFixture::reports_growing("(->wrap (->wrap 1))"));
    }

    #[test]
    fn a_long_chain_of_shrinking_types_reports_nothing() {
        assert!(!CheckFixture::reports_growing("(->wrap (->start 1))"));
    }

    #[test]
    fn growth_is_reported() {
        assert!(CheckFixture::reports_growing("(->tag 1)"));
    }

    #[test]
    fn growth_through_a_boxed_object_is_shown_only_if_the_object_is_made() {
        let made = "(depth-boxed (box (->tag (vec (clone (:value t))))))";
        assert!(CheckFixture::reports_a_depth_of(made));
        let dropped = format!("(let (kept (fn () {made})) 0)");
        assert!(!CheckFixture::reports_a_depth_of(&dropped));
    }

    #[test]
    fn growth_through_a_named_function_that_is_called_is_shown() {
        let called = "(call-with (->tag (vec (clone (:value t)))) depth-of)";
        assert!(CheckFixture::reports_a_depth_of(called));
    }

    #[test]
    fn growth_in_a_constant_that_main_reads_is_reported() {
        assert!(CheckFixture::reports(
            "(use kernel trait)
             (trait growing (depth (fn ((ref self)) int)))
             (defstruct (tag a) :value a)
             (impl growing (tag a) (depth (t) (depth (->tag (vec (clone (:value t)))))))
             (def start (depth (->tag 1)))
             (defn main () (println start))"
        ));
    }

    #[test]
    fn growth_after_the_same_code_ran_at_a_larger_type_reports_nothing() {
        let small = "(twice (twice (twice (twice 1))))";
        let large = format!("(twice (twice (twice (twice {small}))))");
        assert!(!CheckFixture::reports_growing(&format!("(->tag {large})")));
    }

    #[test]
    fn growth_through_a_lambda_is_not_shown_if_the_call_passes_a_named_function() {
        let lambda = "(fn (action value) (println (action 1)) value)";
        let applied = |callee: &str, action: &str| format!("({callee} {action} (:value t))");
        let held = |action: &str| format!("(let (g {lambda}) {})", applied("g", action));
        for call in [applied(lambda, "copy-of"), held("copy-of")] {
            assert!(!CheckFixture::reports_a_tag_of(&call));
        }
        assert!(CheckFixture::reports_a_tag_of(&held("(fn (n) (+ n 1))")));
    }
}
