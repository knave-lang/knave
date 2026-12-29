use crate::core::BindingId;
use crate::expand::Program;
use crate::types::checker::TypeChecker;
use crate::types::component::{DefinitionChecks, NoProbes};
use crate::types::declarations::DeclaredGenerics;
use crate::types::graph::DefinitionGraph;
use crate::types::reports::{ErrorRecovery, PatternBinder, PatternBinders, PatternTypes};
use crate::types::runs::RoundFacts;
use crate::types::ty::Type;

pub(in crate::types) struct PatternRound<'r> {
    program: &'r Program,
    graph: &'r DefinitionGraph<'r>,
    checker: TypeChecker,
}

impl<'r> PatternRound<'r> {
    pub(in crate::types) fn new(
        program: &'r Program,
        graph: &'r DefinitionGraph<'r>,
        mut checker: TypeChecker,
    ) -> Self {
        checker.reports.recovery = ErrorRecovery::passing_over_errors();
        Self {
            program,
            graph,
            checker,
        }
    }

    pub(in crate::types) fn types(mut self, facts: &RoundFacts) -> PatternTypes {
        let mut absorption = (self.checker).collect_program(self.program, self.graph, facts);
        DefinitionChecks::new(&mut self.checker, self.graph, &mut NoProbes)
            .check(self.program.entry.function, &mut absorption);
        let definitions = self.graph.definitions().iter();
        let written = definitions.flat_map(|definition| PatternBinders::inside(definition.value));
        let binders = written
            .filter_map(|binding| Some((binding, self.type_of(binding)?)))
            .collect();
        PatternTypes {
            binders,
            declarations: self.checker.declarations,
            generics: DeclaredGenerics::from(self.checker.generics).origins,
        }
    }

    fn type_of(&mut self, binding: BindingId) -> Option<Type> {
        match self.checker.reports.recovery.binder(binding) {
            Some(PatternBinder::Typed(ty)) => Some(self.settled(ty)),
            Some(PatternBinder::NamesACase) => None,
            None => Some(self.checker.unifier.fresh()),
        }
    }

    fn settled(&self, ty: &Type) -> Type {
        let unifier = &self.checker.unifier;
        let resolved = unifier.resolve(ty);
        let literal = match resolved.innermost_referent() {
            Type::Var(open) => unifier.literal_kind(*open),
            _ => None,
        };
        literal.map_or(resolved, |kind| Type::Primitive(kind.default_type()))
    }
}

#[cfg(test)]
mod tests {
    use crate::core::BindingId;
    use crate::typed_fixtures::TypedSource;
    use crate::types::PatternTypes;
    use crate::types::{CheckRun, DefinitionGraph, RunRules};

    struct MistypedFixture {
        source: TypedSource,
    }

    impl MistypedFixture {
        fn new(source: &str) -> Self {
            Self {
                source: TypedSource::expand(source),
            }
        }

        fn may_be_a_case(&self, name: &str) -> bool {
            self.types().may_be_a_case(self.binder(name), name)
        }

        fn types(&self) -> PatternTypes {
            let program = self.source.program();
            let graph = DefinitionGraph::of(program);
            CheckRun::new(program, &graph, RunRules::default()).pattern_types()
        }

        fn binder(&self, name: &str) -> BindingId {
            self.source.binding_named(name)
        }
    }

    #[test]
    fn a_binder_after_an_error_keeps_its_type() {
        let fixture = MistypedFixture::new(
            "(defn k () (+ 1 \"one\") (match (some 3) ((some stranger) stranger) (none 0)))",
        );
        assert!(!fixture.may_be_a_case("stranger"));
    }

    #[test]
    fn a_binder_of_an_open_type_may_be_a_case_beside_an_error() {
        let fixture = MistypedFixture::new("(defn k (c) (+ 1 \"one\") (match c (stranger 1)))");
        assert!(fixture.may_be_a_case("stranger"));
    }

    #[test]
    fn a_binder_of_an_enum_is_a_case_only_by_the_name_of_one() {
        let fixture = MistypedFixture::new(
            "(defenum color crimson)
(type k (fn (color) int))
(defn k (c) (match c (stranger (+ 1 \"one\"))))",
        );
        assert!(!fixture.may_be_a_case("stranger"));
        let binder = fixture.binder("stranger");
        assert!(fixture.types().may_be_a_case(binder, "crimson"));
    }

    #[test]
    fn a_binder_after_an_arm_of_another_type_keeps_its_type() {
        let fixture =
            MistypedFixture::new("(defn k () (match 3 (4 1) (5 \"two\") (stranger 3)) true)");
        assert!(!fixture.may_be_a_case("stranger"));
    }

    #[test]
    fn a_binder_inside_a_mistyped_pattern_may_be_a_case() {
        let fixture = MistypedFixture::new("(defn k () (match true ((some stranger) stranger)))");
        assert!(fixture.may_be_a_case("stranger"));
    }

    #[test]
    fn a_binder_in_a_call_with_too_many_arguments_keeps_its_type() {
        let fixture = MistypedFixture::new(
            "(defn g (x) (+ x 1))
(defn k () (g (match 3 (stranger 1)) 4))",
        );
        assert!(!fixture.may_be_a_case("stranger"));
    }

    #[test]
    fn a_binder_keeps_its_type_in_a_user_of_a_mistyped_definition() {
        let fixture = MistypedFixture::new(
            "(defn f () (match 3 (4 1)))
(defn k () (f) (match true (stranger 1)))",
        );
        assert!(!fixture.may_be_a_case("stranger"));
    }

    #[test]
    fn a_name_that_is_a_case_in_scope_binds_no_open_value() {
        let fixture = MistypedFixture::new(
            "(defenum color crimson)
(type k (fn (color) int))
(defn k (c) (match c (crimson (+ 1 \"one\"))))",
        );
        assert!(!fixture.may_be_a_case("crimson"));
    }

    #[test]
    fn a_binder_before_the_mistyped_part_of_its_pattern_keeps_its_type() {
        let fixture = MistypedFixture::new(
            "(defenum pair (both int int))
(type k (fn (pair) int))
(defn k (c) (match c ((both stranger \"two\") 1)))",
        );
        assert!(!fixture.may_be_a_case("stranger"));
    }

    #[test]
    fn a_binder_in_a_function_whose_parameter_type_fails_may_be_a_case() {
        let fixture =
            MistypedFixture::new("(defn k () (fn ((c (vec int int))) (match c (stranger 1))))");
        assert!(fixture.may_be_a_case("stranger"));
    }
}
