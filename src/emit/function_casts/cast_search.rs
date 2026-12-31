use super::enclosing_statements::EnclosingStatement;
use super::expectation::Expectation;
use super::expected_places::{ArgumentPlaces, BranchPlaces, CallPlaces, ExpectedPlaces};
use super::found_casts::FoundCasts;
use super::result_places::ResultPlaces;
use crate::emit::let_annotation::LetAnnotation;
use crate::emit::plan::EmitPlan;
use crate::emit::shared_functions::{
    Construction, ConstructionReader, SharedAnnotations, WrittenFunctions,
};
use crate::emit::type_position::TypePosition;
use crate::emit::unnamed_closures::UnnamedClosures;
use crate::ownership::TailLoop;
use crate::types::{
    AccessPath, PassedCall, TypedBinder, TypedBlock, TypedBodyItem, TypedControl, TypedExpr,
    TypedExprKind, TypedLambda, TypedMatch, TypedProgram, TypedStructExpr,
};

pub(super) struct CastSearch<'a> {
    program: &'a TypedProgram,
    results: ResultPlaces<'a>,
    constructions: ConstructionReader<'a>,
    calls: CallPlaces<'a>,
    functions: WrittenFunctions<'a>,
    unnamed_closures: UnnamedClosures<'a>,
    casts: FoundCasts,
}

impl<'a> CastSearch<'a> {
    pub(super) fn new(
        program: &'a TypedProgram,
        plan: &'a EmitPlan<'a>,
        results: ResultPlaces<'a>,
    ) -> Self {
        let definition = &results.definition().value;
        Self {
            program,
            results,
            constructions: ConstructionReader::new(program, plan),
            calls: CallPlaces::new(program, plan, definition),
            functions: WrittenFunctions::new(program, plan),
            unnamed_closures: UnnamedClosures::new(program, plan).within(definition),
            casts: FoundCasts::default(),
        }
    }

    pub(super) fn casts(mut self, result_position: TypePosition) -> FoundCasts {
        let expected = self.results.of_definition(result_position);
        self.expr(&self.results.definition().value, &expected);
        self.casts
    }

    fn expr(&mut self, value: &'a TypedExpr, expected: &ExpectedPlaces) {
        match &value.kind {
            TypedExprKind::Leaf(_) => self.function(value, expected),
            TypedExprKind::Fn(lambda) => {
                self.function(value, expected);
                let expected = self.results.of_body(value, lambda, expected);
                self.block(&lambda.body, &expected);
            }
            TypedExprKind::Control(control) => self.control(value, control, expected),
            TypedExprKind::Borrow(_, inner) => self.expr(inner, &expected.behind_a_borrow()),
            TypedExprKind::Call(..) | TypedExprKind::Variant(..) => self.applied(value, expected),
            _ => self.stored(value),
        }
    }

    fn stored(&mut self, value: &'a TypedExpr) {
        match &value.kind {
            TypedExprKind::Assoc(base, path, item) => self.association(base, path, item),
            TypedExprKind::Struct(built) => self.structure(built),
            TypedExprKind::TraitObject(..) | TypedExprKind::Assign(_) | TypedExprKind::Recur(_) => {
                self.each(value.children(), &ExpectedPlaces::from(Expectation::Fixed));
            }
            _ => self.each(value.children(), &ExpectedPlaces::unknown()),
        }
    }

    fn applied(&mut self, value: &'a TypedExpr, expected: &ExpectedPlaces) {
        if let Some(construction) = self.constructions.read(value) {
            self.construction(value, &construction, expected);
        } else if let Some(call) = PassedCall::of(value) {
            self.call(call, expected);
        }
    }

    fn each(&mut self, values: impl IntoIterator<Item = &'a TypedExpr>, expected: &ExpectedPlaces) {
        for value in values {
            self.expr(value, expected);
        }
    }

    fn function(&mut self, function: &'a TypedExpr, expected: &ExpectedPlaces) {
        if expected.casts_the_whole()
            && SharedAnnotations::new(self.program).can_annotate(&function.ty)
        {
            self.casts.add(function);
        } else {
            self.casts.leave(function);
        }
    }

    fn association(
        &mut self,
        base: &'a TypedExpr,
        path: &'a AccessPath<TypedExpr>,
        item: &'a TypedExpr,
    ) {
        self.expr(base, &ExpectedPlaces::unknown());
        self.each(path.keys(), &ExpectedPlaces::unknown());
        self.expr(item, &ExpectedPlaces::from(Expectation::Fixed));
    }

    fn structure(&mut self, structure: &'a TypedStructExpr) {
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

    fn construction(
        &mut self,
        value: &'a TypedExpr,
        construction: &Construction<'a>,
        expected: &ExpectedPlaces,
    ) {
        let mut places = ArgumentPlaces::of(construction, &value.ty, expected);
        if let Some(held) = self.functions.of_parts(construction) {
            places.cast_clashes_of(&held);
        }
        for part in construction.parts_in_checking_order() {
            let held = self.functions.of_part(construction, part);
            self.expr(part.value, &places.expected_by(part, held.as_ref()));
            places.learn_from(part, held.as_ref());
        }
    }

    fn call(&mut self, call: PassedCall<'a>, expected: &ExpectedPlaces) {
        for position in 0..call.arguments.len() {
            let expected = self.calls.expected_by(call, position, expected);
            self.statement(EnclosingStatement::Argument(call, position), &expected);
        }
        self.callee(call.callee, expected);
    }

    fn callee(&mut self, callee: &'a TypedExpr, expected: &ExpectedPlaces) {
        match &callee.kind {
            TypedExprKind::Fn(inlined) => self.body(inlined, expected),
            _ => self.expr(callee, &ExpectedPlaces::unknown()),
        }
    }

    fn body(&mut self, lambda: &'a TypedLambda, expected: &ExpectedPlaces) {
        if TailLoop::of_closure(lambda).is_some() {
            self.block(&lambda.body, &ExpectedPlaces::from(Expectation::Fixed));
        } else {
            self.block(&lambda.body, expected);
        }
    }

    fn control(
        &mut self,
        value: &'a TypedExpr,
        control: &'a TypedControl,
        expected: &ExpectedPlaces,
    ) {
        match control {
            TypedControl::Block(block) => self.block(block, expected),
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
        value: &'a TypedExpr,
        branches: [&'a TypedExpr; 2],
        expected: &ExpectedPlaces,
    ) {
        let held = self.functions.of(value);
        let mut places = BranchPlaces::of(expected, held.as_ref());
        for branch in branches {
            let held = self.functions.of(branch);
            self.expr(branch, &places.expected_by(held.as_ref()));
            places.fix(held.as_ref());
        }
    }

    fn arms(&mut self, value: &'a TypedExpr, matched: &'a TypedMatch, expected: &ExpectedPlaces) {
        let held = self.functions.of(value);
        let mut places = BranchPlaces::of(expected, held.as_ref());
        for arm in &matched.arms {
            let held = self.functions.of_block(&arm.body);
            self.block(&arm.body, &places.expected_by(held.as_ref()));
            places.fix(held.as_ref());
        }
    }

    fn block(&mut self, block: &'a TypedBlock, expected: &ExpectedPlaces) {
        let tail = block.items.len().saturating_sub(1);
        for (position, item) in block.items.iter().enumerate() {
            match item {
                TypedBodyItem::Let(binder, value) => self.binding(binder, value),
                TypedBodyItem::Expr(value) if position == tail => {
                    self.statement(EnclosingStatement::Expression(value), expected);
                }
                TypedBodyItem::Expr(value) => {
                    self.statement(
                        EnclosingStatement::Expression(value),
                        &ExpectedPlaces::unknown(),
                    );
                }
            }
        }
    }

    fn statement(&mut self, statement: EnclosingStatement<'a>, expected: &ExpectedPlaces) {
        self.calls.enter(statement);
        self.expr(statement.value(), expected);
        self.calls.leave();
    }

    fn binding(&mut self, binder: &TypedBinder, value: &'a TypedExpr) {
        let binder = self.unnamed_closures.annotated(binder, value);
        let value = value.let_block_value().unwrap_or(value);
        let expected = if LetAnnotation::new(self.program).is_emitted(&binder) {
            ExpectedPlaces::from(&binder.ty)
        } else {
            ExpectedPlaces::unknown()
        };
        self.statement(EnclosingStatement::Binding(value), &expected);
    }
}

#[cfg(test)]
mod tests {
    use super::CastSearch;
    use crate::emit::function_casts::result_places::ResultPlaces;
    use crate::emit::test_program::TestProgram;
    use crate::emit::type_position::TypePosition;
    use crate::ownership::Subtree;

    struct CastFixture;

    impl CastFixture {
        const DECLARATIONS: &str = r#"
            (defn seven () 7)
            (defn eight () 8)
            (defn add-up ((one int) (other int)) (+ one other))
            (defn up ((one int)) (+ one 1))
            (defn down ((one int)) (- one 1))
            (def absolute (rust "i64::abs" (fn (int) int)))
            (defn take-off ((one int) (other int)) (- one other))
            (defn width ((text (ref str))) (len text))
            (defn height ((text (ref str))) (+ 1 (len text)))
            (defn run-it ((action (fn () int))) (action))
            (defn run-twice ((action (fn () int))) (+ (action) (action)))
            (defstruct maker :make (fn () (option (fn () int))))
            (def one (rust "&[{0}]" (where ('a a) (fn (a) (ref 'a (slice a))))))
            (def listed (rust "vec![{0}, {1}]" (where (a) (fn (a a) (vec a)))))
            (type same (where (a) (fn (a) a)))
            (defn same (value) value)
            (type total (fn ((pair (ref (slice (fn () int))) int)) int))
            (defn total (counted) (match counted ((pair changes n) (+ n (len changes)))))
            (defenum (crate a) (packed a a) empty)
            (type applied (where (a b) (fn (a (fn (a) b)) b)))
            (defn applied (one change) (change one))
            (type beside (where (a) (fn ((option a) (option a)) int)))
            (defn beside (_one _other) 2)
            (type apart (where (a b) (fn ((option a) b) int)))
            (defn apart (_one _other) 2)
            (type counted (where (a b) (fn (b (result a b)) int)))
            (defn counted (_count _slot) 2)
            (defenum rota (slots (vec (option (fn () int)))) (days (hash-map int (fn () int))))
            (defenum window (shown (ref (slice (option (fn () int))))))
            (type length (fn ((ref (vec (option (fn () int))))) int))
            (defn length (slots) (len slots))
            (type weeks (fn ((ref (vec (hash-map int (fn () int))))) int))
            (defn weeks (maps) (len maps))
            (type front (fn ((ref (vec (option (fn () int))))) (option (ref (option (fn () int))))))
            (defn front (slots) (first slots))
            (type length-of-any (where (a) (fn ((ref (vec a))) int)))
            (defn length-of-any (slots) (len slots))
            (def filled-twice? (rust "({0}.is_some() && {0}.is_some())" (where (a) (fn ((option a)) bool))))
            (def record! (rust "{{ {0}.push({1}.is_some()); {0}.len() }}" (where (a) (fn ((mut (vec bool)) (option a)) usize))))
            (def replace! (rust "{{ *{0} = {1}.is_some(); *{0} }}" (where (a) (fn ((mut bool) (option a)) bool))))
            (def refilled! (rust "{{ *{0} = true; *{0} = false; {1} }}" (where ('a a) (fn ((mut bool) (option (ref 'a a))) (option (ref 'a a))))))
            (def longest (rust "{0}.into_iter().chain({1}).count()" (where (a b) (fn ((option a) (option b)) usize))))
            (type grow! (fn ((mut (vec int)) (option (ref (option (fn () int))))) int))
            (defn grow! (sizes slot) (push! sizes 1) (if (some? slot) (len sizes) 0))
        "#;

        fn cast_count(body: &str) -> usize {
            Self::cast_count_of("main", &format!("(defn main () {body})"))
        }

        fn cast_count_of(name: &str, definitions: &str) -> usize {
            let source = format!("{} {definitions}", Self::DECLARATIONS);
            let program = TestProgram::checked(source.leak());
            let definition = program.definition(name);
            let plan = program.plan();
            let places = ResultPlaces::new((program.program(), &plan), definition);
            let casts =
                CastSearch::new(program.program(), &plan, places).casts(TypePosition::StaticResult);
            (Subtree::of(&definition.value).into_iter())
                .filter(|value| casts.contain(value))
                .count()
        }
    }

    #[test]
    fn the_first_of_two_functions_takes_a_cast() {
        for body in [
            "(println (len (vec (some seven) (some eight))))",
            "(println (len (vec (ref (some seven)) (ref (some eight)))))",
            "(println (len (vec (same (crate/packed seven eight)) (crate/packed seven eight))))",
            "(println (len (hash-map 0 (same (crate/packed seven eight)) 1 (crate/packed seven eight))))",
            "(println (len (vec (err 3) (if (= 1 1) (ok seven) (ok eight)))))",
            "(println (len (hash-map 0 (if (= 1 1) seven seven) 1 eight 2 seven)))",
        ] {
            assert_eq!(CastFixture::cast_count(body), 1, "{body}");
        }
    }

    #[test]
    fn a_function_behind_a_borrow_takes_no_cast() {
        let body = "(println (len (vec (ref seven) (ref eight))))";
        assert_eq!(CastFixture::cast_count(body), 0);
    }

    #[test]
    fn a_payload_that_rust_checks_last_takes_no_cast() {
        for body in [
            "(println (some? (some (crate/packed + (if (= 1 1) add-up take-off)))))",
            "(println (some? (some (crate/packed (rust \"{0} + {1}\" (fn (int int) int)) (if (= 1 1) add-up take-off)))))",
            "(println (some? (some (crate/packed (fn () 1) (if (= 1 1) seven eight)))))",
        ] {
            assert_eq!(CastFixture::cast_count(body), 0, "{body}");
        }
    }

    #[test]
    fn a_named_payload_that_rust_checks_first_takes_a_cast() {
        for body in [
            "(println (some? (some (crate/packed seven (if (= 1 1) seven eight)))))",
            "(println (some? (some (crate/packed absolute (if (= 1 1) up down)))))",
        ] {
            assert_eq!(CastFixture::cast_count(body), 1, "{body}");
        }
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
    fn a_function_that_a_let_names_leaves_its_sibling_without_a_cast() {
        let body = "(println (len (vec eight (let (action seven) action))))";
        assert_eq!(CastFixture::cast_count(body), 0);
    }

    #[test]
    fn functions_that_a_call_joins_or_gives_back_take_no_cast() {
        for body in [
            "(println ((unwrap-or (some seven) eight)))",
            "(println (len (vec (some seven) (identity (some eight)))))",
            "(println (len (vec (some seven) (unwrap (some (if (= 1 1) (some seven) (some eight)))))))",
            "(println ((reduce (range 0 2) seven (fn (held turn) eight))))",
            "(println (len (listed (some seven) (some eight))))",
            "(println (len (applied 1 (fn (turn) (hash-map turn seven)))))",
            "(let ((slot (option (fn () int))) (same (if (= 1 1) (some seven) (some eight)))) (println (some? slot)))",
            "(println (len (vec (hash-map 1 seven) (identity (hash-map 1 eight)))))",
            "(println (apart (unwrap (some (if (= 1 1) (some seven) (some eight)))) 1))",
            "(println (some? (loop (n 0) (if (> n 1) (some seven) (if (= n 7) (some eight) (recur (+ n 1)))))))",
        ] {
            assert_eq!(CastFixture::cast_count(body), 0, "{body}");
        }
    }

    #[test]
    fn an_argument_beside_another_of_its_type_parameter_takes_no_cast() {
        let body = "(println (beside (if (= 1 1) (some seven) (some eight)) (some seven)))";
        assert_eq!(CastFixture::cast_count(body), 0);
    }

    #[test]
    fn an_argument_apart_from_the_other_functions_takes_a_cast() {
        for body in [
            "(println (apart (if (= 1 1) (some seven) (some eight)) seven))",
            "(println (counted 1 (if (= 1 1) (ok seven) (ok eight))))",
        ] {
            assert_eq!(CastFixture::cast_count(body), 1, "{body}");
        }
    }

    #[test]
    fn only_the_first_branch_of_a_passed_result_takes_a_cast() {
        let body =
            "(println ((unwrap-ok (if (= 1 1) (ok seven) (if (= 1 2) (ok eight) (err 3))))))";
        assert_eq!(CastFixture::cast_count(body), 1);
    }

    #[test]
    fn a_place_whose_declared_type_names_the_function_type_takes_no_cast() {
        for body in [
            "(println (some? (some (rota/slots (vec (some seven) (some eight))))))",
            "(println (length (ref (vec (some seven) (some eight)))))",
            "(println (length (vec (some seven) (some eight))))",
        ] {
            assert_eq!(CastFixture::cast_count(body), 0, "{body}");
        }
    }

    #[test]
    fn one_function_in_a_map_takes_a_cast_where_the_place_declares_the_function_type() {
        for body in [
            "(println (some? (some (rota/days (hash-map 1 seven)))))",
            "(println (weeks (vec (hash-map 1 seven))))",
        ] {
            assert_eq!(CastFixture::cast_count(body), 1, "{body}");
        }
    }

    #[test]
    fn a_borrowed_vector_takes_a_cast_only_where_the_emitted_rust_lifts_it_into_a_let() {
        for (body, casts) in [
            (
                "(println (some? (front (vec (some seven) (some eight)))))",
                0,
            ),
            (
                "(let (slot (front (vec (some seven) (some eight)))) (println (some? slot)))",
                1,
            ),
            (
                "(let (slot (if (= 1 1) (front (vec (some seven) (some eight))) none)) (println (some? slot)))",
                1,
            ),
            ("(front (vec (some seven) (some eight))) (println 1)", 0),
        ] {
            assert_eq!(CastFixture::cast_count(body), casts, "{body}");
        }
    }

    #[test]
    fn a_borrowed_vector_takes_a_cast_only_in_an_argument_that_the_emitted_rust_binds() {
        for (body, casts) in [
            (
                "(println (filled-twice? (front (vec (some seven) (some eight)))))",
                1,
            ),
            (
                "(println (longest (front (vec (some seven) (some eight))) (some 1)))",
                0,
            ),
            (
                "(local seen (vec true)) (println (record! seen (front (vec (some seven) (some eight)))))",
                1,
            ),
            (
                "(local filled true) (println (replace! filled (front (vec (some seven) (some eight)))))",
                0,
            ),
            (
                "(local sizes (vec 1)) (println (grow! sizes (front (vec (some seven) (if (> (len sizes) 0) (some eight) (some seven))))))",
                1,
            ),
            (
                "(local sizes (vec 1)) (println (grow! sizes (front (vec (some seven) (some eight)))))",
                0,
            ),
            (
                "(println (filled-twice? (some (length (vec (some seven) (some eight))))))",
                0,
            ),
            (
                "(local filled true) (println (some? (refilled! filled (front (vec (some seven) (some eight))))))",
                1,
            ),
        ] {
            assert_eq!(CastFixture::cast_count(body), casts, "{body}");
        }
    }

    #[test]
    fn a_slice_of_a_type_parameter_leaves_the_first_function_its_cast() {
        let body = "(println (length-of-any (vec (some seven) (some eight))))";
        assert_eq!(CastFixture::cast_count(body), 1);
    }

    #[test]
    fn a_slice_that_the_emitted_rust_borrows_from_a_vector_leaves_the_functions_their_casts() {
        for (body, casts) in [
            ("(println (length (do (vec (some seven) (some eight)))))", 1),
            (
                "(println (length (if (= 1 1) (vec (some seven)) (vec (some eight)))))",
                2,
            ),
            (
                "(println (some? (some (window/shown (ref (vec (some seven) (some eight)))))))",
                1,
            ),
        ] {
            assert_eq!(CastFixture::cast_count(body), casts, "{body}");
        }
    }

    #[test]
    fn each_branch_in_an_only_item_takes_a_cast() {
        for body in [
            "(println (len (vec (if (= 1 1) (some seven) (some eight)))))",
            "(println (len (hash-map 1 (if (= 1 1) (some seven) (some eight)))))",
        ] {
            assert_eq!(CastFixture::cast_count(body), 2, "{body}");
        }
    }

    #[test]
    fn a_branch_that_begins_as_a_function_pointer_takes_no_cast() {
        let body = "(println (len (vec (vec) (if (= 1 1) (vec eight seven) (vec seven)))))";
        assert_eq!(CastFixture::cast_count(body), 0);
    }

    #[test]
    fn each_branch_after_one_from_elsewhere_takes_a_cast() {
        let body = "(let ((chosen (fn () int)) seven) \
                     (println (some? (if (= 1 1) (some chosen) \
                                         (if (= 1 2) (some seven) (some eight))))))";
        assert_eq!(CastFixture::cast_count(body), 2);
    }

    #[test]
    fn each_map_in_a_written_type_takes_a_cast() {
        let body = "(let ((maps (vec (hash-map int (fn () int)))) \
                          (vec (hash-map 1 seven) (hash-map 1 eight))) \
                     (println (len maps)))";
        assert_eq!(CastFixture::cast_count(body), 2);
    }

    #[test]
    fn a_map_after_one_of_a_function_pointer_takes_a_cast() {
        let body = "(println (len (vec (hash-map 1 (vec seven eight)) (hash-map 1 (vec seven)))))";
        assert_eq!(CastFixture::cast_count(body), 1);
    }

    #[test]
    fn each_branch_of_a_receiver_takes_a_cast() {
        let body = "(println ((unwrap (if (= 1 1) (some seven) (some eight)))))";
        assert_eq!(CastFixture::cast_count(body), 2);
    }

    #[test]
    fn one_function_in_a_written_template_takes_no_cast() {
        let body = "(println (total (same (pair (one seven) 1))))";
        assert_eq!(CastFixture::cast_count(body), 0);
    }

    #[test]
    fn a_returned_closure_takes_no_cast() {
        for result in [
            "(fn () (fn () (vec (some seven) (some eight))))",
            "(pair (fn () (vec (some seven) (some eight))) 1)",
        ] {
            let definitions = format!("(defn made () {result}) (defn main ())");
            assert_eq!(
                CastFixture::cast_count_of("made", &definitions),
                0,
                "{result}"
            );
        }
    }
}
