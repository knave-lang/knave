use std::borrow::Cow;

use super::carried_reach::CarriedReach;
use super::carried_sources::CarriedSources;
use super::carried_type::CarriedType;
use super::compiler_signature::CompilerSignature;
use super::declared_sources::DeclaredSources;
use super::hidden_lifetimes::HiddenLifetimes;
use super::signature_author::SignatureAuthor;
use super::signature_shape::SignatureShape;
use crate::core::Native;
use crate::ownership::signature_ties::SignatureTies;
use crate::types::owners::HeldBorrows;
use crate::types::{
    Lifetime, Pipelines, Scheme, Type, TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf,
    TypedProgram,
};

pub struct CalledSignature<'p> {
    shape: SignatureShape<'p>,
    callee: CalleeKind,
}

enum CalleeKind {
    Template,
    Compiler,
    Function(SignatureTies),
}

impl<'p> CalledSignature<'p> {
    pub fn of_definition(
        program: &'p TypedProgram,
        definition: &'p TypedDefinition,
    ) -> Option<Self> {
        match definition.value.lambda_value() {
            Some(lambda) => {
                let ties = SignatureTies::of(program, definition, lambda);
                Self::of_function(program, definition, ties)
            }
            None => {
                let native = Self::native_of(&definition.value);
                Self::of_template(program, &definition.scheme, native)
            }
        }
    }

    fn native_of(value: &TypedExpr) -> Option<&Native> {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => template.native.as_ref(),
            _ => None,
        }
    }

    pub fn of_template(
        program: &'p TypedProgram,
        scheme: &'p Scheme,
        native: Option<&Native>,
    ) -> Option<Self> {
        let author = SignatureAuthor::of_template(native);
        let shape = SignatureShape::of(program, scheme, author)?;
        Some(Self {
            shape,
            callee: CalleeKind::Template,
        })
    }

    pub fn of_compiler_template(program: &'p TypedProgram, callee: &TypedExpr) -> Option<Self> {
        let CompilerSignature { parameters, result } = CompilerSignature::of(callee)?;
        Some(Self {
            shape: SignatureShape {
                program,
                parameters: Cow::Owned(parameters),
                result: Cow::Owned(result),
                links: Vec::new(),
                author: SignatureAuthor::Prelude,
            },
            callee: CalleeKind::Compiler,
        })
    }

    pub fn of_function(
        program: &'p TypedProgram,
        definition: &'p TypedDefinition,
        ties: SignatureTies,
    ) -> Option<Self> {
        let shape = SignatureShape::of(program, &definition.scheme, SignatureAuthor::Program)?;
        Some(Self {
            shape,
            callee: CalleeKind::Function(ties),
        })
    }

    pub fn shape(&self) -> &SignatureShape<'p> {
        &self.shape
    }

    pub(super) fn result_from(&self, position: usize, sources: &CarriedSources) -> CarriedType {
        if sources.is_empty() || self.only_reads(position) {
            return CarriedType::Free;
        }
        if self.captures_every_argument() {
            return CarriedType::Whole;
        }
        let names_the_argument = self.may_name_in_the_result(position);
        let reach = if names_the_argument && self.may_lend_an_unnamed_lifetime(sources) {
            CarriedReach::with_unnamed_lifetimes(self.shape.program, sources.clone())
        } else {
            CarriedReach::without_unnamed_lifetimes(self.shape.program, sources.clone())
        };
        reach.carried_by(&self.shape.result)
    }

    fn only_reads(&self, position: usize) -> bool {
        matches!(self.callee, CalleeKind::Compiler) && position != 0
    }

    fn captures_every_argument(&self) -> bool {
        let pipelines = Pipelines::new(self.shape.program.declarations.types().rust_types());
        matches!(self.callee, CalleeKind::Function(_))
            && pipelines.may_hold_a_closure(&self.shape.result)
    }

    fn may_lend_an_unnamed_lifetime(&self, sources: &CarriedSources) -> bool {
        let holds_a_lifetime = |parameter: &Type| {
            let held = DeclaredSources::of(self.shape.program, parameter, &CarriedType::Whole);
            !held.lifetimes.is_empty()
        };
        !sources.lifetimes.is_empty() || !self.shape.parameters.iter().any(holds_a_lifetime)
    }

    fn may_name_in_the_result(&self, position: usize) -> bool {
        match &self.callee {
            CalleeKind::Function(SignatureTies::Named(sharing)) => sharing.contains(&position),
            _ => true,
        }
    }

    pub(super) fn stores(&self, position: usize, sources: &CarriedSources, other: usize) -> bool {
        let place = &self.shape.parameters[other];
        sources.are_mentioned_by(place)
            || sources.captures.hold_the_borrow() && self.may_store_a_function(place)
            || self.stores_an_unnamed_borrow(sources, [position, other])
    }

    fn stores_an_unnamed_borrow(&self, sources: &CarriedSources, positions: [usize; 2]) -> bool {
        match &self.callee {
            CalleeKind::Compiler | CalleeKind::Template => {
                let [_, other] = positions;
                !sources.name_nothing()
                    && self.may_store_an_unnamed_borrow(&self.shape.parameters[other])
            }
            CalleeKind::Function(ties) => {
                sources.lifetimes.contains(&Lifetime::Elided) && ties.share(positions)
            }
        }
    }

    fn may_store_a_function(&self, parameter: &Type) -> bool {
        let held = HeldBorrows::new(self.shape.program);
        match parameter {
            Type::Ref(_, place) if held.may_hold_a_function(place) => held.may_change_inside(place),
            Type::Mut(_, place) => held.may_hold_a_function(place),
            _ => (parameter.parts().into_iter()).any(|part| self.may_store_a_function(part)),
        }
    }

    fn may_store_an_unnamed_borrow(&self, parameter: &Type) -> bool {
        let held = HeldBorrows::new(self.shape.program);
        let hidden = HiddenLifetimes::new(self.shape.program);
        match parameter {
            Type::Ref(_, place) if hidden.are_in(place) => held.may_change_inside(place),
            Type::Mut(_, place) if hidden.are_in(place) => true,
            _ => (parameter.parts().into_iter()).any(|part| self.may_store_an_unnamed_borrow(part)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CalledSignature, CarriedType};
    use crate::ownership::OwnershipChecker;
    use crate::ownership::carried::{
        FollowedArgument, FunctionFlow, PassedFunctions, UnknownFunctions,
    };
    use crate::types::{InstantiationReport, TypedDefinition, TypedProgramFixture};

    struct ReadingFunctions;

    impl PassedFunctions for ReadingFunctions {
        fn flow_of(&self, _position: usize, inputs: &[CarriedType]) -> Option<FunctionFlow> {
            Some(FunctionFlow {
                result: CarriedType::Free,
                parameters: vec![CarriedType::Free; inputs.len()],
            })
        }
    }

    struct SignatureFixture {
        typed: TypedProgramFixture,
    }

    impl SignatureFixture {
        fn new(source: &str) -> Self {
            let mut typed = TypedProgramFixture::new(&format!(
                "{source}
                 (defstruct label :text (ref str))
                 (deftype (cell item) (rust \"std::cell::RefCell<{{0}}>\"))
                 (deftype file (rust \"std::fs::File\"))
                 (deftrait drawn (draw (fn ((ref self)) int)))
                 (defn main ())"
            ));
            let verdict =
                OwnershipChecker::check(typed.program_mut(), &InstantiationReport::default());
            assert!(!verdict.is_refused(), "the source checks");
            Self { typed }
        }

        fn definition(&self, name: &str) -> &TypedDefinition {
            let program = self.typed.program();
            (program.modules.iter())
                .flat_map(|module| &module.definitions)
                .find(|definition| program.bindings.get(definition.binding).name() == name)
                .expect("the source defines the name")
        }

        fn untied(source: &str) -> Vec<usize> {
            let fixture = Self::new(source);
            let signature = CalledSignature::of_definition(
                fixture.typed.program(),
                fixture.definition("called"),
            )
            .expect("the definition is a function");
            (0..signature.shape().parameters.len())
                .filter(|position| FollowedArgument::whole(&signature, *position).is_untied())
                .collect()
        }

        fn may_store(source: &str, position: usize, other: usize) -> bool {
            let fixture = Self::new(source);
            let definition = fixture.definition("called");
            let signature = CalledSignature::of_definition(fixture.typed.program(), definition)
                .expect("the definition is a function");
            FollowedArgument::whole(&signature, position).may_be_stored_in(other)
        }

        fn follow_a_capture<Answer>(
            written_type: &str,
            answer: impl FnOnce(FollowedArgument<'_, '_>) -> Answer,
        ) -> Answer {
            let fixture = Self::new(&format!("(def called (rust \"{{0}}\" {written_type}))"));
            let definition = fixture.definition("called");
            let signature = CalledSignature::of_definition(fixture.typed.program(), definition)
                .expect("the definition is a function");
            let captured = (0, &CarriedType::Whole);
            answer(FollowedArgument::new(
                &signature,
                captured,
                &ReadingFunctions,
            ))
        }

        fn may_store_a_capture(parameter: &str) -> bool {
            let written_type = format!("(fn ((fn () int) {parameter}) unit)");
            Self::follow_a_capture(&written_type, |capture| capture.may_be_stored_in(1))
        }

        fn result_of(source: &str, carried: &CarriedType) -> CarriedType {
            let fixture = Self::new(source);
            let definition = fixture.definition("called");
            let signature = CalledSignature::of_definition(fixture.typed.program(), definition)
                .expect("the definition is a function");
            FollowedArgument::new(&signature, (0, carried), &UnknownFunctions).result()
        }

        fn carried_by_template(written_type: &str, carried: &CarriedType) -> CarriedType {
            let source = format!("(def called (rust \"{{0}}\" {written_type}))");
            Self::result_of(&source, carried)
        }

        fn untied_by_template(written_type: &str) -> Vec<usize> {
            Self::untied(&format!("(def called (rust \"{{0}}\" {written_type}))"))
        }
    }

    #[test]
    fn a_captured_borrow_is_stored_only_where_a_function_can_be_written() {
        for (parameter, is_stored) in [
            ("(mut (vec (fn () int)))", true),
            ("(ref (cell (fn () int)))", true),
            ("(ref (vec (fn () int)))", false),
            ("(mut (vec int))", false),
        ] {
            assert_eq!(
                SignatureFixture::may_store_a_capture(parameter),
                is_stored,
                "{parameter}"
            );
        }
    }

    #[test]
    fn an_iterator_result_may_hold_a_captured_borrow() {
        for (result, is_free) in [("(iterator int)", false), ("int", true)] {
            let written_type = format!("(fn ((fn () int)) {result})");
            let carried =
                SignatureFixture::follow_a_capture(&written_type, |capture| capture.result());
            assert_eq!(carried.is_free(), is_free, "{result}");
        }
    }

    #[test]
    fn a_written_lifetime_that_the_result_leaves_out_unties_its_argument() {
        let written = "(where ('a 'b) (fn ((ref 'a str) (ref 'b str)) (ref 'b str)))";
        assert_eq!(SignatureFixture::untied_by_template(written), [0]);
    }

    #[test]
    fn an_inferred_signature_that_names_its_lifetime_unties_the_rest() {
        let source = "(defn called (x y) (->label :text x) (subs y 0 1))";
        assert_eq!(SignatureFixture::untied(source), [0]);
    }

    #[test]
    fn a_written_signature_of_a_function_unties_the_rest() {
        let source = "
            (type called (where ('a 'b) (fn ((ref 'a str) (ref 'b str)) (ref 'b str))))
            (defn called (x y) y)";
        assert_eq!(SignatureFixture::untied(source), [0]);
    }

    #[test]
    fn a_result_with_an_elided_lifetime_ties_every_borrow() {
        let written = "(fn ((ref str) int) (ref str))";
        assert_eq!(SignatureFixture::untied_by_template(written), [1]);
    }

    #[test]
    fn a_result_whose_type_hides_a_lifetime_ties_every_argument() {
        let written = "(where ('a) (fn ((ref 'a str)) label))";
        assert!(SignatureFixture::untied_by_template(written).is_empty());
    }

    #[test]
    fn an_iterator_result_unties_an_argument_whose_written_lifetime_it_leaves_out() {
        let written = "(where ('a 'b) (fn ((ref 'a str) (ref 'b str)) (iterator (ref 'b str))))";
        assert_eq!(SignatureFixture::untied_by_template(written), [0]);
    }

    #[test]
    fn an_iterator_result_ties_an_argument_whose_borrow_has_no_name() {
        for written in [
            "(where ('b) (fn ((ref str) (ref 'b str)) (iterator (ref 'b str))))",
            "(where (a 'b) (fn (a (ref 'b str)) (iterator (ref 'b str))))",
            "(where ('b) (fn ((iterator (ref 'b str)) (ref 'b str)) (iterator int)))",
        ] {
            assert!(
                SignatureFixture::untied_by_template(written).is_empty(),
                "{written}"
            );
        }
    }

    #[test]
    fn a_function_whose_result_is_an_iterator_captures_every_argument() {
        let source = "
            (type called (where ('a 'b)
              (fn ((ref 'a (vec int)) (ref 'b (vec int))) (iterator (ref 'b int)))))
            (defn called (x y) (iter y))";
        assert!(SignatureFixture::untied(source).is_empty());
    }

    #[test]
    fn a_type_parameter_is_a_source() {
        let written = "(where (a b) (fn ((ref a) b) b))";
        assert_eq!(SignatureFixture::untied_by_template(written), [0]);
    }

    #[test]
    fn a_function_argument_may_link_two_type_parameters() {
        let written = "(where (a b) (fn (a (fn (a) b)) b))";
        assert!(SignatureFixture::untied_by_template(written).is_empty());
    }

    #[test]
    fn a_bound_that_names_another_type_may_link_the_two() {
        let written = "(where ((a (partial-eq b)) b) (fn ((ref a) b) b))";
        assert!(SignatureFixture::untied_by_template(written).is_empty());
    }

    #[test]
    fn a_trait_object_in_the_result_ties_every_argument() {
        let written = "(where ('a) (fn ((ref 'a str)) (box drawn)))";
        assert!(SignatureFixture::untied_by_template(written).is_empty());
    }

    #[test]
    fn a_place_that_hides_a_lifetime_may_store_another_argument() {
        let written = "(where ('a 'b) (fn ((mut label) (ref 'a str) (ref 'b str)) (ref 'b str)))";
        assert_eq!(SignatureFixture::untied_by_template(written), [0]);
        let without_a_result = "(where ('a) (fn ((mut label) (ref 'a str)) unit))";
        assert_eq!(SignatureFixture::untied_by_template(without_a_result), [0]);
    }

    #[test]
    fn a_shared_borrow_of_a_plain_struct_stores_no_other_argument() {
        let written = "(where ('a) (fn ((ref label) (ref 'a str)) unit))";
        assert_eq!(SignatureFixture::untied_by_template(written), [0, 1]);
        let iterating =
            "(where ('a 'b) (fn ((ref 'a label) (ref 'b str)) (iterator (ref 'b str))))";
        assert!(SignatureFixture::untied_by_template(iterating).is_empty());
        let plain_borrow = CarriedType::Free.borrowed();
        assert_eq!(
            SignatureFixture::carried_by_template(iterating, &plain_borrow),
            CarriedType::Free
        );
    }

    #[test]
    fn an_iterator_may_capture_an_iterator_argument() {
        let written = "(where ('b) (fn ((iterator int) (ref 'b str)) (iterator (ref 'b str))))";
        assert!(SignatureFixture::untied_by_template(written).is_empty());
    }

    #[test]
    fn a_shared_borrow_of_an_unknown_rust_type_may_store_another_argument() {
        let written =
            "(where ('a 'b) (fn ((ref (cell label)) (ref 'a str) (ref 'b str)) (ref 'b str)))";
        assert_eq!(SignatureFixture::untied_by_template(written), [0]);
    }

    #[test]
    fn a_partly_tied_argument_leaves_the_others_untied() {
        let written = "(where ('a 'b 'c)
            (fn ((ref 'c str) (pair (ref 'a str) (ref 'b str))) (ref 'b str)))";
        assert_eq!(SignatureFixture::untied_by_template(written), [0]);
    }

    #[test]
    fn an_argument_that_another_argument_may_store_is_tied() {
        let written = "(where ('a 'b)
            (fn ((mut (vec (ref 'a str))) (ref 'a str) (ref 'b str)) (ref 'b str)))";
        assert!(SignatureFixture::untied_by_template(written).is_empty());
    }

    #[test]
    fn a_function_argument_that_mentions_no_source_links_nothing() {
        for function in ["(fn (int) int)", "(fn ((ref file)) b)", "(fn (b) int)"] {
            let written = format!("(where (b) (fn ((ref file) {function} b) b))");
            assert!(
                SignatureFixture::untied_by_template(&written).contains(&0),
                "{function}"
            );
        }
        let inferred = "(defn called (x f y) (->label :text x) (println (f 1)) (subs y 0 1))";
        assert!(SignatureFixture::untied(inferred).contains(&0));
    }

    #[test]
    fn two_function_arguments_may_link_through_a_third_type() {
        let written = "(where (a b c) (fn (a (fn (c) b) (fn (a) c)) b))";
        let borrow = CarriedType::Free.borrowed();
        assert!(!SignatureFixture::carried_by_template(written, &borrow).is_free());
    }

    #[test]
    fn a_function_stores_only_what_its_signature_lets_it_store() {
        let source = "
            (type called (fn ((ref file) (mut (vec (ref str))) (ref str)) (ref str)))
            (defn called (g log t) (push! log t) t)";
        assert_eq!(SignatureFixture::untied(source), [0]);
        let storing = "
            (type called (fn ((ref str) (mut (vec (ref str))) (ref str)) (ref str)))
            (defn called (g log t) (push! log g) t)";
        assert!(!SignatureFixture::untied(storing).contains(&0));
        assert!(SignatureFixture::may_store(storing, 0, 1));
        let without_a_store = "
            (type called (fn ((mut (vec (ref str)))  (ref str)) int))
            (defn called (log t) (len t))";
        assert_eq!(SignatureFixture::untied(without_a_store), [0, 1]);
    }

    #[test]
    fn a_result_carries_the_part_that_its_type_names() {
        let pair = "(pair (ref 'a file) (ref 'b str))";
        let first_part = SignatureFixture::carried_by_template(
            "(where (a b) (fn (a b) (pair a b)))",
            &CarriedType::Free.borrowed(),
        );
        for (result, is_free) in [("(ref 'a file)", false), ("(ref 'b str)", true)] {
            let written = format!("(where ('a 'b) (fn ((ref {pair})) {result}))");
            let carried =
                SignatureFixture::carried_by_template(&written, &first_part.clone().borrowed());
            assert_eq!(carried.is_free(), is_free, "{result}");
        }
    }

    #[test]
    fn a_hidden_lifetime_passes_from_one_call_to_the_next() {
        let fixture = SignatureFixture::new(
            "(def made (rust \"{0}\" (where ('a) (fn ((ref 'a str)) label))))
             (def called (rust \"{0}\" (fn (label) label)))",
        );
        let result_of = |name: &str, carried: &CarriedType| {
            let signature =
                CalledSignature::of_definition(fixture.typed.program(), fixture.definition(name))
                    .expect("the definition is a function");
            FollowedArgument::new(&signature, (0, carried), &UnknownFunctions).result()
        };
        let made = result_of("made", &CarriedType::Free.borrowed());
        assert!(!made.is_free());
        assert_eq!(result_of("called", &made), made);
    }

    #[test]
    fn a_borrow_of_a_carried_place_carries_it() {
        let written = "(where ('a b) (fn (b (ref 'a int)) (ref 'a b)))";
        assert_eq!(
            SignatureFixture::carried_by_template(written, &CarriedType::Whole),
            CarriedType::Whole.borrowed()
        );
    }

    #[test]
    fn a_function_that_hides_one_argument_in_its_result_unties_the_rest() {
        let source = "(defn called (x y) (println x) (->label :text y))";
        assert_eq!(SignatureFixture::untied(source), [0]);
    }

    #[test]
    fn an_argument_that_holds_no_borrow_is_stored_nowhere() {
        let written = "(fn ((mut label) int) unit)";
        assert!(SignatureFixture::untied_by_template(written).contains(&1));
    }

    #[test]
    fn a_function_stores_nothing_in_a_place_apart_from_its_result() {
        let fixture = SignatureFixture::new(
            "(defn called (kept text) (println (:text kept)) (subs text 0 1))",
        );
        let signature =
            CalledSignature::of_definition(fixture.typed.program(), fixture.definition("called"))
                .expect("the definition is a function");
        let text = FollowedArgument::whole(&signature, 1);
        assert!(!text.may_be_stored_in(0));
    }

    #[test]
    fn a_type_parameter_stays_out_of_a_borrow_that_another_argument_lends() {
        let borrow = CarriedType::Free.borrowed();
        for (written, is_free) in [
            ("(where (a) (fn (a (ref str)) (ref str)))", true),
            ("(where (a) (fn (a (option (ref str))) (ref str)))", true),
            (
                "(where ((a (partial-eq b)) b) (fn (a b (ref str)) (ref str)))",
                true,
            ),
            ("(where (a) (fn (a) label))", false),
            (
                "(where (a) (fn (a (fn (a) (ref str)) (ref str)) (ref str)))",
                false,
            ),
            (
                "(where (a) (fn (a (vec (fn (a) (ref str))) (ref str)) (ref str)))",
                false,
            ),
            (
                "(where (a) (fn (a (fn (a) int) (ref str)) (ref str)))",
                true,
            ),
        ] {
            let carried = SignatureFixture::carried_by_template(written, &borrow);
            assert_eq!(carried.is_free(), is_free, "{written}");
        }
    }

    #[test]
    fn a_bare_type_parameter_comes_only_from_an_argument_of_its_type() {
        for (written, returned) in [
            ("(where (a) (fn (a) a))", Some(vec![0])),
            ("(where (a) (fn (int a a) a))", Some(vec![1, 2])),
            ("(where (a) (fn (int) a))", Some(vec![])),
            ("(where (a) (fn (a (vec a)) a))", None),
            ("(where (a) (fn (a) (vec a)))", None),
        ] {
            let fixture =
                SignatureFixture::new(&format!("(def called (rust \"{{0}}\" {written}))"));
            let program = fixture.typed.program();
            let signature = CalledSignature::of_definition(program, fixture.definition("called"))
                .expect("the definition is a function");
            assert_eq!(
                signature.shape().returned_parameters(),
                returned,
                "{written}"
            );
        }
    }
}
