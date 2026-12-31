use rustc_hash::FxHashMap;

use super::declarations::DeclaredTypes;
use super::display::TypeDisplay;
use super::expectation::Expectation;
use super::literal_defaults::LiteralDefaults;
use super::problems::{MismatchContext, TypeProblems};
use super::spelled_apart::SpelledApart;
use super::text_meet::TextMeet;
use super::ty::{Type, TypeVar};
use super::unifier::{LiteralKind, Unifier, UnifyError};
use super::view_coercion::ViewCoercion;
use crate::core::{BindingId, PrimitiveType};
use crate::diagnostic::Diagnostic;
use crate::source::Span;

pub(super) struct Unification<'a> {
    unifier: &'a mut Unifier,
    display: TypeDisplay<'a>,
    declarations: DeclaredTypes<'a>,
    enclosing: Option<Span>,
    literal_defaults: &'a LiteralDefaults,
}

impl<'a> Unification<'a> {
    pub(super) fn new(
        unifier: &'a mut Unifier,
        display: TypeDisplay<'a>,
        declarations: DeclaredTypes<'a>,
    ) -> Self {
        Self {
            unifier,
            display,
            declarations,
            enclosing: None,
            literal_defaults: LiteralDefaults::none(),
        }
    }

    pub(super) fn within(
        self,
        enclosing: Option<Span>,
        literal_defaults: &'a LiteralDefaults,
    ) -> Self {
        Self {
            enclosing,
            literal_defaults,
            ..self
        }
    }

    pub(super) fn expect(
        &mut self,
        expectation: Expectation,
        found: &Type,
        span: Span,
    ) -> Result<(), Diagnostic> {
        if *found == Type::Primitive(PrimitiveType::Never)
            || self.coerces(expectation.expected, found, span)
        {
            return Ok(());
        }
        let unified = (self.unifier).unify_erasing_text(expectation.expected, found, span);
        match unified {
            Ok(TextMeet::Agreed) => Ok(()),
            Ok(TextMeet::LayersDiffer) => Err(self.mismatch(expectation, found, span)),
            Err(UnifyError::Infinite) => Err(TypeProblems::infinite(span)),
            Err(_) => Err(self.explained_mismatch(expectation, found, span)),
        }
    }

    pub(super) fn coerces(&mut self, expected: &Type, found: &Type, span: Span) -> bool {
        match (
            self.unifier.substitution().resolve(expected),
            self.unifier.substitution().resolve(found),
        ) {
            (Type::Ref(_, shared), Type::Ref(_, owned)) => {
                ViewCoercion::new(&shared, &owned).views_string()
                    || self.coerces(&shared, &owned, span)
            }
            (Type::Ref(_, shared), Type::Mut(_, mutable)) => {
                self.unifier.unify(&shared, &mutable, span).is_ok()
            }
            (Type::Mut(_, slice), Type::Mut(_, vector)) => self.coerces(&slice, &vector, span),
            (view, owned) => self.unifies_viewed_items(ViewCoercion::new(&view, &owned), span),
        }
    }

    pub(super) fn describe(&self, described: &Type) -> String {
        self.describe_in(self.display, described)
    }

    pub(super) fn plain_mismatch(&self, expected: &Type, found: &Type, span: Span) -> Diagnostic {
        let (expected, found) = self.describe_apart(expected, found);
        TypeProblems::mismatch(&expected, &found, span, MismatchContext::Plain)
    }

    fn describe_apart(&self, expected: &Type, found: &Type) -> (String, String) {
        SpelledApart::new(self.display).described_pair(expected, found, |display, shown| {
            self.describe_in(display, shown)
        })
    }

    pub(super) fn describe_all_apart(&self, compared: &[&Type]) -> Vec<String> {
        let describe = |display, shown: &Type| self.describe_in(display, shown);
        let display = SpelledApart::new(self.display).spelling(compared, describe);
        (compared.iter())
            .map(|shown| describe(display, shown))
            .collect()
    }

    fn describe_in(&self, display: TypeDisplay<'_>, described: &Type) -> String {
        match described {
            Type::Var(var)
                if let Some(result) =
                    self.unifier.substitution().literal(*var).defaulted_result() =>
            {
                format!("`{}`", display.show(&Type::Primitive(result.default)))
            }
            Type::Var(var) => (self.unifier.substitution().literal_kind(*var))
                .map_or("`_`", LiteralKind::described)
                .to_string(),
            other => format!("`{}`", display.show(&self.with_defaulted_results(other))),
        }
    }

    fn with_defaulted_results(&self, shown: &Type) -> Type {
        let mut defaults = FxHashMap::default();
        self.collect_defaulted_results(shown, &mut defaults);
        shown.substitute_vars(&defaults)
    }

    fn collect_defaulted_results(&self, shown: &Type, defaults: &mut FxHashMap<TypeVar, Type>) {
        if let Type::Var(var) = shown
            && let Some(result) = self.unifier.substitution().literal(*var).defaulted_result()
        {
            defaults.insert(*var, Type::Primitive(result.default));
        }
        for part in shown.parts() {
            self.collect_defaulted_results(part, defaults);
        }
    }

    fn unifies_viewed_items(&mut self, coercion: ViewCoercion, span: Span) -> bool {
        let Some(items) = self.declarations.viewed_items(coercion) else {
            return false;
        };
        items
            .iter()
            .all(|(item, element)| self.unifier.unify(item, element, span).is_ok())
    }

    fn explained_mismatch(&self, expectation: Expectation, found: &Type, span: Span) -> Diagnostic {
        let expected = self.unifier.substitution().resolve(expectation.expected);
        let function =
            self.failed_defaulted_result(&expected, &self.unifier.substitution().resolve(found));
        let diagnostic = self.mismatch(expectation, found, span);
        (self.literal_defaults).explain_result_default(function, diagnostic)
    }

    fn failed_defaulted_result(&self, expected: &Type, found: &Type) -> Option<BindingId> {
        match (expected, found) {
            (Type::Var(expected_var), Type::Var(found_var)) => self
                .refused_by(*expected_var, found)
                .or_else(|| self.refused_by(*found_var, expected)),
            (Type::Var(var), other) | (other, Type::Var(var)) => self.refused_by(*var, other),
            (
                Type::Function(_, expected_parameters, expected_result),
                Type::Function(_, found_parameters, found_result),
            ) => self
                .first_failed_defaulted_result(expected_parameters, found_parameters)
                .or_else(|| self.failed_defaulted_result(expected_result, found_result)),
            (
                Type::Named(expected_binding, expected_arguments),
                Type::Named(found_binding, found_arguments),
            ) if expected_binding == found_binding => {
                self.first_failed_defaulted_result(expected_arguments, found_arguments)
            }
            (Type::Ref(_, expected), Type::Ref(_, found))
            | (Type::Mut(_, expected), Type::Mut(_, found)) => {
                self.failed_defaulted_result(expected, found)
            }
            _ => None,
        }
    }

    fn first_failed_defaulted_result(
        &self,
        expected: &[Type],
        found: &[Type],
    ) -> Option<BindingId> {
        (expected.iter().zip(found))
            .find_map(|(expected, found)| self.failed_defaulted_result(expected, found))
    }

    fn refused_by(&self, var: TypeVar, other: &Type) -> Option<BindingId> {
        let result = self
            .unifier
            .substitution()
            .literal(var)
            .defaulted_result()?;
        (*other != Type::Primitive(result.default)).then_some(result.function)
    }

    fn mismatch(&self, expectation: Expectation, found: &Type, span: Span) -> Diagnostic {
        let expected = self.unifier.substitution().resolve(expectation.expected);
        let found = self.unifier.substitution().resolve(found);
        match &expected {
            Type::Generic(_) => TypeProblems::generic_mismatch(
                &self.display.show(&expected),
                &self.describe(&found),
                span,
            ),
            _ => {
                let (expected_described, found_described) = self.describe_apart(&expected, &found);
                let diagnostic = TypeProblems::mismatch(
                    &expected_described,
                    &found_described,
                    span,
                    expectation.context,
                );
                let help = self.declarations.mismatch_help(&expected, &found, span);
                match help.filter(|_| self.enclosing != Some(span)) {
                    Some(help) => diagnostic.with_help(help),
                    None => diagnostic,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashMap;

    use super::Unification;
    use crate::core::{BindingId, ClosureKind, PrimitiveType};
    use crate::diagnostic::Diagnostic;
    use crate::source::{SourceId, Span};
    use crate::typed_fixtures::TypedSource;
    use crate::types::declarations::{DeclaredTypes, TypeDeclarations};
    use crate::types::display::TypeDisplay;
    use crate::types::expectation::Expectation;
    use crate::types::literal_defaults::LiteralDefaults;
    use crate::types::result_reopening::ResultReopening;
    use crate::types::typed::TypedDefinition;
    use crate::types::unifier::{LiteralKind, Unifier};
    use crate::types::{
        DefinitionGraph, GenericId, GenericParam, InstantiationReport, Type, TypedProgram,
    };

    struct UnificationFixture {
        program: TypedProgram,
        types: TypeDeclarations,
        unifier: Unifier,
        generics: FxHashMap<GenericId, GenericParam>,
        span: Span,
    }

    impl UnificationFixture {
        const SOURCE: &str = "
            (defstruct reading :value i64)
            (defn readings ((items (vec i64))) items)
            (defn window ((items (ref (slice i64)))) (len items))
            (defn octets ((items (ref (slice u8)))) (len items))
            (defn measure ((sample (ref reading))) (:value sample))
            (defn main () (println \"Leaf\"))";

        fn new() -> Self {
            let generic = GenericParam {
                id: Self::generic(),
                name: "T".into(),
                bounds: Vec::new(),
            };
            let mut program = TypedSource::expand(Self::SOURCE).typed();
            let types = program.declarations.take_types();
            Self {
                program,
                types,
                unifier: Unifier::default(),
                generics: FxHashMap::from_iter([(Self::generic(), generic)]),
                span: Span::new(SourceId::new(0), 0..0),
            }
        }

        fn unification(&mut self) -> Unification<'_> {
            let display = TypeDisplay::new(&self.program.bindings, &self.generics);
            let declarations = DeclaredTypes::new(&self.types);
            Unification::new(&mut self.unifier, display, declarations)
        }

        fn expect(&mut self, expected: &Type, found: &Type) -> Result<(), Diagnostic> {
            let span = self.span;
            self.unification()
                .expect(Expectation::plain(expected), found, span)
        }

        fn resolved(&self, value: &Type) -> Type {
            self.unifier.substitution().resolve(value)
        }

        fn mismatch_label(&mut self, expected: &Type, found: &Type) -> String {
            let diagnostic = self.expect(expected, found).expect_err("the types differ");
            diagnostic.primary().message().to_string()
        }

        fn describe(&mut self, described: &Type) -> String {
            self.unification().describe(described)
        }

        fn parameter(&self, function: &str) -> Type {
            let definition = self
                .program
                .modules
                .iter()
                .flat_map(|module| &module.definitions)
                .find(|definition| self.program.bindings.get(definition.binding).name() == function)
                .expect("the source defines the function");
            let Type::Function(_, parameters, _) = &definition.scheme.body else {
                panic!("a defn has a function type");
            };
            parameters[0].clone()
        }

        fn referent(&self, function: &str) -> Type {
            self.parameter(function).referent().clone()
        }

        fn generic() -> GenericId {
            GenericId::new(0)
        }

        fn integer() -> Type {
            Type::Primitive(PrimitiveType::I64)
        }

        fn boolean() -> Type {
            Type::Primitive(PrimitiveType::Bool)
        }

        fn string() -> Type {
            Type::Primitive(PrimitiveType::String)
        }

        fn text() -> Type {
            Type::Primitive(PrimitiveType::Str)
        }

        fn view() -> Type {
            Type::shared(Self::text())
        }

        fn view_of_a_view() -> Type {
            Type::shared(Self::view())
        }

        fn function(parameter: Type, result: Type) -> Type {
            Type::Function(ClosureKind::Fn, vec![parameter], Box::new(result))
        }

        fn unify_exactly(&mut self, expected: &Type, found: &Type) -> bool {
            let span = self.span;
            self.unifier.unify(expected, found, span).is_ok()
        }
    }

    #[test]
    fn views_of_text_at_one_depth_fit() {
        let mut fixture = UnificationFixture::new();
        let view = UnificationFixture::view();
        assert!(fixture.expect(&view, &view).is_ok());
    }

    #[test]
    fn text_behind_another_layer_of_reference_is_a_mismatch() {
        let mut fixture = UnificationFixture::new();
        let view = UnificationFixture::view();
        let view_of_a_view = UnificationFixture::view_of_a_view();
        assert_eq!(
            fixture.mismatch_label(&view, &view_of_a_view),
            "expected `(ref str)`, found `(ref (ref str))`"
        );
    }

    #[test]
    fn a_fit_carries_on_past_text_whose_layers_differ() {
        let mut fixture = UnificationFixture::new();
        let result = fixture.unifier.variables().fresh();
        let expected = UnificationFixture::function(UnificationFixture::view(), result.clone());
        let found = UnificationFixture::function(
            UnificationFixture::view_of_a_view(),
            UnificationFixture::integer(),
        );
        assert!(fixture.expect(&expected, &found).is_err());
        assert_eq!(fixture.resolved(&result), UnificationFixture::integer());
    }

    #[test]
    fn text_behind_a_settled_variable_carries_its_layers() {
        let mut fixture = UnificationFixture::new();
        let settled = fixture.unifier.variables().fresh();
        assert!(fixture.unify_exactly(&settled, &UnificationFixture::text()));
        let result = fixture.unifier.variables().fresh();
        let expected = UnificationFixture::function(Type::shared(settled), result.clone());
        let found = UnificationFixture::function(
            UnificationFixture::view_of_a_view(),
            UnificationFixture::integer(),
        );
        assert!(fixture.expect(&expected, &found).is_err());
        assert_eq!(fixture.resolved(&result), UnificationFixture::integer());
    }

    #[test]
    fn a_view_of_a_variable_settled_to_a_view_counts_both_layers() {
        let mut fixture = UnificationFixture::new();
        let settled = fixture.unifier.variables().fresh();
        assert!(fixture.unify_exactly(&settled, &UnificationFixture::view()));
        let result = fixture.unifier.variables().fresh();
        let expected = UnificationFixture::function(Type::shared(settled), result.clone());
        let found =
            UnificationFixture::function(UnificationFixture::text(), UnificationFixture::integer());
        assert!(fixture.expect(&expected, &found).is_err());
        assert_eq!(fixture.resolved(&result), UnificationFixture::integer());
    }

    #[test]
    fn an_open_variable_behind_a_view_settles_to_the_rest_of_the_text() {
        let mut fixture = UnificationFixture::new();
        let open = fixture.unifier.variables().fresh();
        let view_of_open = Type::shared(open.clone());
        let view_of_a_view = UnificationFixture::view_of_a_view();
        assert!(fixture.expect(&view_of_open, &view_of_a_view).is_ok());
        assert_eq!(fixture.resolved(&open), UnificationFixture::view());
    }

    #[test]
    fn unification_outside_a_fit_keeps_text_layers_apart() {
        let mut fixture = UnificationFixture::new();
        let view = UnificationFixture::view();
        let view_of_a_view = UnificationFixture::view_of_a_view();
        assert!(!fixture.unify_exactly(&view, &view_of_a_view));
    }

    #[test]
    fn a_borrowed_string_fits_a_string_view() {
        let mut fixture = UnificationFixture::new();
        let view = Type::shared(UnificationFixture::text());
        let borrowed = Type::shared(UnificationFixture::string());
        assert!(fixture.expect(&view, &borrowed).is_ok());
    }

    #[test]
    fn a_string_view_does_not_fit_a_borrowed_string() {
        let mut fixture = UnificationFixture::new();
        let view = Type::shared(UnificationFixture::text());
        let borrowed = Type::shared(UnificationFixture::string());
        assert!(fixture.expect(&borrowed, &view).is_err());
    }

    #[test]
    fn a_string_borrowed_twice_fits_a_borrowed_view() {
        let mut fixture = UnificationFixture::new();
        let view = Type::shared(Type::shared(UnificationFixture::text()));
        let borrowed = Type::shared(Type::shared(UnificationFixture::string()));
        assert!(fixture.expect(&view, &borrowed).is_ok());
    }

    #[test]
    fn a_mutable_borrow_fits_a_shared_one_and_settles_its_referent() {
        let mut fixture = UnificationFixture::new();
        let referent = fixture.unifier.variables().fresh();
        let shared = Type::shared(referent.clone());
        let mutable = Type::mutable(UnificationFixture::integer());
        assert!(fixture.expect(&shared, &mutable).is_ok());
        assert_eq!(fixture.resolved(&referent), UnificationFixture::integer());
    }

    #[test]
    fn a_mutable_borrow_of_another_type_does_not_fit_a_shared_one() {
        let mut fixture = UnificationFixture::new();
        let shared = Type::shared(UnificationFixture::boolean());
        let mutable = Type::mutable(UnificationFixture::integer());
        assert!(fixture.expect(&shared, &mutable).is_err());
    }

    #[test]
    fn a_borrowed_vector_fits_a_borrowed_slice_of_its_items() {
        let mut fixture = UnificationFixture::new();
        let slice = fixture.parameter("window");
        let vector = Type::shared(fixture.parameter("readings"));
        assert!(fixture.expect(&slice, &vector).is_ok());
    }

    #[test]
    fn a_mutably_borrowed_vector_fits_a_mutable_slice_of_its_items() {
        let mut fixture = UnificationFixture::new();
        let slice = Type::mutable(fixture.referent("window"));
        let vector = Type::mutable(fixture.parameter("readings"));
        assert!(fixture.expect(&slice, &vector).is_ok());
    }

    #[test]
    fn a_borrowed_vector_does_not_fit_a_slice_of_other_items() {
        let mut fixture = UnificationFixture::new();
        let slice = fixture.parameter("octets");
        let vector = Type::shared(fixture.parameter("readings"));
        assert!(fixture.expect(&slice, &vector).is_err());
    }

    #[test]
    fn a_mismatch_names_the_expected_type_then_the_found_one() {
        let mut fixture = UnificationFixture::new();
        let label = fixture.mismatch_label(
            &UnificationFixture::integer(),
            &UnificationFixture::boolean(),
        );
        assert_eq!(label, "expected `int`, found `bool`");
    }

    #[test]
    fn a_mismatch_names_what_a_variable_has_settled_to() {
        let mut fixture = UnificationFixture::new();
        let settled = fixture.unifier.variables().fresh();
        fixture
            .expect(&settled, &UnificationFixture::integer())
            .expect("an open variable fits");
        let label = fixture.mismatch_label(&settled, &UnificationFixture::boolean());
        assert_eq!(label, "expected `int`, found `bool`");
    }

    #[test]
    fn a_mismatch_against_a_type_parameter_names_the_parameter() {
        let mut fixture = UnificationFixture::new();
        let generic = Type::Generic(UnificationFixture::generic());
        let label = fixture.mismatch_label(&generic, &UnificationFixture::boolean());
        assert_eq!(label, "expected `T`, found `bool`");
    }

    #[test]
    fn a_mismatch_against_a_type_parameter_says_it_stands_for_every_type() {
        let mut fixture = UnificationFixture::new();
        let generic = Type::Generic(UnificationFixture::generic());
        let diagnostic = fixture
            .expect(&generic, &UnificationFixture::boolean())
            .expect_err("a parameter fits no concrete type");
        assert_eq!(
            diagnostic.notes(),
            ["`T` is a type parameter, so this code must work for every type `T` stands for"]
        );
    }

    #[test]
    fn a_type_that_would_contain_itself_is_reported_as_infinite() {
        let mut fixture = UnificationFixture::new();
        let open = fixture.unifier.variables().fresh();
        let diagnostic = fixture
            .expect(&open, &Type::shared(open.clone()))
            .expect_err("the type contains itself");
        assert_eq!(diagnostic.title(), "this value's type would contain itself");
    }

    #[test]
    fn an_open_integer_literal_is_described_as_an_integer() {
        let mut fixture = UnificationFixture::new();
        let literal = (fixture.unifier.variables()).fresh_literal(LiteralKind::Integer);
        assert_eq!(fixture.describe(&literal), "an integer");
    }

    #[test]
    fn an_open_float_literal_is_described_as_a_float() {
        let mut fixture = UnificationFixture::new();
        let literal = (fixture.unifier.variables()).fresh_literal(LiteralKind::Float);
        assert_eq!(fixture.describe(&literal), "a float");
    }

    #[test]
    fn an_unknown_type_is_described_as_an_underscore() {
        let mut fixture = UnificationFixture::new();
        let unknown = fixture.unifier.variables().fresh();
        assert_eq!(fixture.describe(&unknown), "`_`");
    }

    #[test]
    fn a_known_type_is_described_in_backticks() {
        let mut fixture = UnificationFixture::new();
        assert_eq!(fixture.describe(&UnificationFixture::integer()), "`int`");
    }

    struct ReopenedResultFixture {
        program: TypedProgram,
        defaults: LiteralDefaults,
        unifier: Unifier,
        generics: FxHashMap<GenericId, GenericParam>,
        types: TypeDeclarations,
    }

    impl ReopenedResultFixture {
        const SOURCE: &str = "
            (defn zero () 0)
            (defn readings ((items (vec i64))) items)
            (defn main ()
              (println (+ (zero) 1))
              (println (+ (zero) (the i32 4)))
              (println (len (readings (vec 1)))))";

        fn new() -> Self {
            let source = TypedSource::expand(Self::SOURCE);
            let mut program = source.typed();
            let graph = DefinitionGraph::of(source.program());
            let report = InstantiationReport::of(source.program(), &graph, &program);
            let defaults = LiteralDefaults::of(&report, &program);
            let types = program.declarations.take_types();
            Self {
                program,
                defaults,
                unifier: Unifier::default(),
                generics: FxHashMap::default(),
                types,
            }
        }

        fn definition(&self, name: &str) -> &TypedDefinition {
            self.program
                .modules
                .iter()
                .flat_map(|module| &module.definitions)
                .find(|definition| self.program.bindings.get(definition.binding).name() == name)
                .expect("the source defines the function")
        }

        fn reopened_zero(&mut self) -> Type {
            let zero = self.definition("zero").binding;
            let returning_int = Type::Function(
                ClosureKind::Fn,
                Vec::new(),
                Box::new(Type::Primitive(PrimitiveType::I64)),
            );
            let Type::Function(_, _, result) =
                ResultReopening::new(self.unifier.variables()).reopen(returning_int, zero)
            else {
                panic!("a function type stays a function type");
            };
            *result
        }

        fn vector_of(&self, item: Type) -> Type {
            let Type::Function(_, parameters, _) = &self.definition("readings").scheme.body else {
                panic!("a defn has a function type");
            };
            let Type::Named(vector, _) = &parameters[0] else {
                panic!("readings takes a vector");
            };
            Type::Named(*vector, vec![item])
        }

        fn mismatch(&mut self, expected: &Type, found: &Type) -> Diagnostic {
            let display =
                TypeDisplay::new(&self.program.bindings, &self.generics).outside_messages();
            let declarations = DeclaredTypes::new(&self.types);
            let span = Span::new(SourceId::new(0), 0..0);
            Unification::new(&mut self.unifier, display, declarations)
                .within(None, &self.defaults)
                .expect(Expectation::plain(expected), found, span)
                .expect_err("the types differ")
        }

        fn narrow() -> Type {
            Type::Primitive(PrimitiveType::I32)
        }
    }

    #[test]
    fn a_reopened_result_inside_a_vector_shows_its_default_and_gets_the_help() {
        let mut fixture = ReopenedResultFixture::new();
        let reopened = fixture.reopened_zero();
        let expected = fixture.vector_of(ReopenedResultFixture::narrow());
        let found = fixture.vector_of(reopened);
        let mismatch = fixture.mismatch(&expected, &found);
        assert_eq!(
            mismatch.primary().message(),
            "expected `(vec i32)`, found `(vec int)`"
        );
        assert_eq!(mismatch.helps().len(), 1);
    }

    #[test]
    fn a_reopened_result_behind_a_reference_gets_the_help() {
        let mut fixture = ReopenedResultFixture::new();
        let reopened = fixture.reopened_zero();
        let expected = Type::shared(ReopenedResultFixture::narrow());
        let mismatch = fixture.mismatch(&expected, &Type::shared(reopened));
        assert_eq!(mismatch.helps().len(), 1);
    }

    #[test]
    fn a_reopened_result_behind_a_mutable_reference_shows_its_default() {
        let mut fixture = ReopenedResultFixture::new();
        let reopened = fixture.reopened_zero();
        let expected = Type::mutable(ReopenedResultFixture::narrow());
        let mismatch = fixture.mismatch(&expected, &Type::mutable(reopened));
        assert!(mismatch.primary().message().ends_with("`(mut int)`"));
        assert_eq!(mismatch.helps().len(), 1);
    }

    #[test]
    fn a_float_literal_meeting_a_reopened_result_gets_the_help() {
        let mut fixture = ReopenedResultFixture::new();
        let reopened = fixture.reopened_zero();
        let float = (fixture.unifier.variables()).fresh_literal(LiteralKind::Float);
        let mismatch = fixture.mismatch(&float, &reopened);
        assert_eq!(mismatch.helps().len(), 1);
    }

    #[test]
    fn a_mismatch_beside_a_reopened_result_gets_no_help() {
        let mut fixture = ReopenedResultFixture::new();
        let reopened = fixture.reopened_zero();
        let expected = fixture.vector_of(Type::bool());
        let found = Type::Named(BindingId::from_index(0), vec![reopened]);
        let mismatch = fixture.mismatch(&expected, &found);
        assert!(mismatch.helps().is_empty());
    }
}
