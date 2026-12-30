use super::expectation::Expectation;
use super::expected_places::{ExpectedPlaces, SiblingPlaces};
use super::found_casts::FoundCasts;
use crate::emit::let_annotation::LetAnnotation;
use crate::emit::plan::EmitPlan;
use crate::emit::shared_functions::{
    Application, ApplicationReader, SharedAnnotations, WrittenFunctions,
};
use crate::emit::unnamed_closures::UnnamedClosures;
use crate::types::{
    AccessPath, PassedCall, TypedBinder, TypedBlock, TypedBodyItem, TypedControl, TypedExpr,
    TypedExprKind, TypedMatch, TypedProgram, TypedStructExpr,
};

pub(super) struct CastSearch<'a> {
    program: &'a TypedProgram,
    applications: ApplicationReader<'a>,
    functions: WrittenFunctions<'a>,
    unnamed_closures: UnnamedClosures<'a>,
    casts: FoundCasts,
}

impl<'a> CastSearch<'a> {
    pub(super) fn new(
        program: &'a TypedProgram,
        plan: &'a EmitPlan<'a>,
        definition: &'a TypedExpr,
    ) -> Self {
        Self {
            program,
            applications: ApplicationReader::new(program, plan),
            functions: WrittenFunctions::new(program, plan),
            unnamed_closures: UnnamedClosures::new(program, plan).within(definition),
            casts: FoundCasts::default(),
        }
    }

    pub(super) fn casts(mut self, definition: &TypedExpr, expected: &ExpectedPlaces) -> FoundCasts {
        self.expr(definition, expected);
        self.casts
    }

    fn expr(&mut self, value: &TypedExpr, expected: &ExpectedPlaces) {
        match &value.kind {
            TypedExprKind::Leaf(_) => self.function(value, expected),
            TypedExprKind::Fn(lambda) => {
                self.function(value, expected);
                self.block(&lambda.body, &expected.within(lambda.params.len()));
            }
            TypedExprKind::Control(control) => self.control(value, control, expected),
            TypedExprKind::Borrow(_, inner) => self.expr(inner, &expected.within(0)),
            TypedExprKind::Call(..) | TypedExprKind::Variant(..) => self.applied(value, expected),
            _ => self.stored(value),
        }
    }

    fn stored(&mut self, value: &TypedExpr) {
        match &value.kind {
            TypedExprKind::Assoc(base, path, item) => self.association(base, path, item),
            TypedExprKind::Struct(built) => self.structure(built),
            TypedExprKind::TraitObject(..) | TypedExprKind::Assign(_) | TypedExprKind::Recur(_) => {
                self.each(value.children(), &ExpectedPlaces::from(Expectation::Fixed));
            }
            _ => self.each(value.children(), &ExpectedPlaces::unknown()),
        }
    }

    fn applied(&mut self, value: &TypedExpr, expected: &ExpectedPlaces) {
        if let Some(application) = self.applications.read(value) {
            self.application(value, &application, expected);
        } else if let Some(call) = PassedCall::of(value) {
            self.other_call(call, expected);
        }
    }

    fn each<'e>(
        &mut self,
        values: impl IntoIterator<Item = &'e TypedExpr>,
        expected: &ExpectedPlaces,
    ) {
        for value in values {
            self.expr(value, expected);
        }
    }

    fn function(&mut self, function: &TypedExpr, expected: &ExpectedPlaces) {
        if expected.casts_the_whole()
            && SharedAnnotations::new(self.program).can_annotate(&function.ty)
        {
            self.casts.add(function);
        } else {
            self.casts.leave(function);
        }
    }

    fn association(&mut self, base: &TypedExpr, path: &AccessPath<TypedExpr>, item: &TypedExpr) {
        self.expr(base, &ExpectedPlaces::unknown());
        self.each(path.keys(), &ExpectedPlaces::unknown());
        self.expr(item, &ExpectedPlaces::from(Expectation::Fixed));
    }

    fn structure(&mut self, structure: &TypedStructExpr) {
        match structure {
            TypedStructExpr::New(_, fields) => {
                self.each(
                    fields.iter().map(|(_, field)| field),
                    &ExpectedPlaces::from(Expectation::Fixed),
                );
            }
            TypedStructExpr::Update(_, base, fields) => {
                self.expr(base, &ExpectedPlaces::unknown());
                self.each(
                    fields.iter().map(|(_, field)| field),
                    &ExpectedPlaces::from(Expectation::Fixed),
                );
            }
            TypedStructExpr::Field(owner, _) => self.expr(owner, &ExpectedPlaces::unknown()),
        }
    }

    fn application(
        &mut self,
        value: &TypedExpr,
        application: &Application<'_>,
        expected: &ExpectedPlaces,
    ) {
        let mut places = if self.functions.are_typed_by_parts(application) {
            SiblingPlaces::of_typing_parts(application, &value.ty, expected)
        } else {
            SiblingPlaces::of_parts(application, &value.ty, expected)
        };
        if let Some(held) = self.functions.of_parts(application) {
            places.cast_clashes_of(&held);
        }
        for (position, part) in application.parts_in_checking_order() {
            let part_places = application.part_places(part);
            let held = self.functions.of_part(application, part);
            let mut expected = places.expected_by(held.as_ref()).within_part(&part_places);
            if !application.passes_result_type_to(position) {
                expected = expected.without_opaque_type();
            }
            self.expr(part.value, &expected);
            places.fix_part(&part_places, held.as_ref());
        }
    }

    fn other_call(&mut self, call: PassedCall<'_>, expected: &ExpectedPlaces) {
        self.each(
            call.arguments.iter().map(|argument| &argument.value),
            &ExpectedPlaces::from(Expectation::Fixed),
        );
        self.callee(call.callee, expected);
    }

    fn callee(&mut self, callee: &TypedExpr, expected: &ExpectedPlaces) {
        match &callee.kind {
            TypedExprKind::Fn(inlined) => self.block(&inlined.body, expected),
            _ => self.expr(callee, &ExpectedPlaces::unknown()),
        }
    }

    fn control(&mut self, value: &TypedExpr, control: &TypedControl, expected: &ExpectedPlaces) {
        match control {
            TypedControl::Block(block) => match value.let_block_value() {
                Some(bound) if !value.holds_written_type() => {
                    self.expr(bound, &expected.before_a_binding());
                }
                _ => self.block(block, expected),
            },
            TypedControl::If(test, then, otherwise) => {
                self.expr(test, &ExpectedPlaces::unknown());
                self.branches(value, [then, otherwise], expected);
            }
            TypedControl::Match(matched) => {
                self.expr(&matched.value, &ExpectedPlaces::unknown());
                self.arms(value, matched, expected);
            }
        }
    }

    fn branches(
        &mut self,
        value: &TypedExpr,
        branches: [&TypedExpr; 2],
        expected: &ExpectedPlaces,
    ) {
        let held = self.functions.of(value);
        let mut places = SiblingPlaces::of_branches(expected, held.as_ref());
        for branch in branches {
            let held = self.functions.of(branch);
            self.expr(branch, &places.expected_by(held.as_ref()));
            places.fix_branch(held.as_ref());
        }
    }

    fn arms(&mut self, value: &TypedExpr, matched: &TypedMatch, expected: &ExpectedPlaces) {
        let held = self.functions.of(value);
        let mut places = SiblingPlaces::of_branches(expected, held.as_ref());
        for arm in &matched.arms {
            let held = self.functions.of_block(&arm.body);
            self.block(&arm.body, &places.expected_by(held.as_ref()));
            places.fix_branch(held.as_ref());
        }
    }

    fn block(&mut self, block: &TypedBlock, expected: &ExpectedPlaces) {
        let tail = block.items.len().saturating_sub(1);
        for (position, item) in block.items.iter().enumerate() {
            match item {
                TypedBodyItem::Let(binder, value) => self.binding(binder, value),
                TypedBodyItem::Expr(value) if position == tail => self.expr(value, expected),
                TypedBodyItem::Expr(value) => self.expr(value, &ExpectedPlaces::unknown()),
            }
        }
    }

    fn binding(&mut self, binder: &TypedBinder, value: &TypedExpr) {
        let binder = self.unnamed_closures.annotated(binder, value);
        let value = value.let_block_value().unwrap_or(value);
        let expected = if LetAnnotation::new(self.program).is_emitted(&binder) {
            ExpectedPlaces::from(&binder.ty)
        } else {
            ExpectedPlaces::unknown()
        };
        self.expr(value, &expected);
    }
}

#[cfg(test)]
mod tests {
    use super::CastSearch;
    use crate::emit::function_casts::expected_places::ExpectedPlaces;
    use crate::emit::test_program::TestProgram;
    use crate::ownership::Subtree;

    struct CastFixture;

    impl CastFixture {
        const DECLARATIONS: &str = r#"
            (defn seven () 7)
            (defn eight () 8)
            (defn width ((text (ref str))) (len text))
            (defn height ((text (ref str))) (+ 1 (len text)))
            (defn run-it ((action (fn () int))) (action))
            (defn run-twice ((action (fn () int))) (+ (action) (action)))
            (defstruct maker :make (fn () (option (fn () int))))
            (def one (rust "&[{0}]" (where ('a a) (fn (a) (ref 'a (slice a))))))
            (type same (where (a) (fn (a) a)))
            (defn same (value) value)
            (type total (fn ((pair (ref (slice (fn () int))) int)) int))
            (defn total (counted) (match counted ((pair changes n) (+ n (len changes)))))
        "#;

        fn cast_count(body: &str) -> usize {
            let source = format!("{} (defn main () {body})", Self::DECLARATIONS);
            let program = TestProgram::checked(source.leak());
            let definition = program.definition_value("main");
            let plan = program.plan();
            let casts = CastSearch::new(program.program(), &plan, definition)
                .casts(definition, &ExpectedPlaces::opaque());
            (Subtree::of(definition).into_iter())
                .filter(|value| casts.contain(value))
                .count()
        }
    }

    #[test]
    fn the_first_of_two_functions_takes_a_cast() {
        let body = "(println (len (vec (some seven) (some eight))))";
        assert_eq!(CastFixture::cast_count(body), 1);
    }

    #[test]
    fn a_function_whose_type_cannot_be_written_takes_no_cast() {
        for body in [
            "(println (len (vec (some width) (some height))))",
            "(println (len (vec (some run-it) (some run-twice))))",
        ] {
            assert_eq!(CastFixture::cast_count(body), 0, "{body}");
        }
    }

    #[test]
    fn a_closure_in_a_field_leaves_its_result_to_the_type_of_the_field() {
        let body =
            "(println (some? ((:make (->maker (fn () (if (= 1 1) (some seven) (some eight))))))))";
        assert_eq!(CastFixture::cast_count(body), 0);
    }

    #[test]
    fn a_function_that_a_let_names_beside_a_sibling_takes_no_second_cast() {
        let body = "(println (len (vec eight (let (action seven) action))))";
        assert_eq!(CastFixture::cast_count(body), 1);
    }

    #[test]
    fn one_function_in_a_written_template_takes_no_cast() {
        let body = "(println (total (same (pair (one seven) 1))))";
        assert_eq!(CastFixture::cast_count(body), 0);
    }
}
