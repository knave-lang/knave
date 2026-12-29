use super::argument_scope::ArgumentScope;
use super::drop_scope::DropScope;
use super::emitted_parameters::EmittedParameters;
use super::kept_argument::KeptArgument;
use super::lenders::Lenders;
use super::lent_value::LentValue;
use super::local_owners::LocalOwners;
use super::owned_clones::OwnedClones;
use super::walk_memory::WalkMemory;
use crate::core::BindingId;
use crate::ownership::bound_locals::{BoundLocal, BoundLocals};
use crate::ownership::call_result_sources::CallResultSources;
use crate::ownership::held_parts::HeldParts;
use crate::ownership::kept_call::KeptCall;
use crate::ownership::kept_temporary_problems::{KeptValue, WrittenParameterUse};
use crate::ownership::owned_parameters::OwnedParameters;
use crate::ownership::promoted_constants::PromotedConstants;
use crate::ownership::result_scope::ResultScope;
use crate::types::owners::BuiltParts;
use crate::types::{
    CopyRules, ParameterModes, TypedBinder, TypedBlock, TypedExpr, TypedExprKind, TypedLeaf,
    TypedProgram,
};

pub struct LentTemporary<'p> {
    lenders: Lenders<'p>,
    copy: CopyRules<'p>,
    emitted_parameters: EmittedParameters<'p>,
}

impl<'p> LentTemporary<'p> {
    pub fn new(
        program: &'p TypedProgram,
        sources: CallResultSources<'p>,
        parts: &'p BuiltParts<'p>,
    ) -> Self {
        Self {
            lenders: Lenders {
                program,
                sources,
                holders: HeldParts::new(program),
                parts,
                constants: PromotedConstants::new(program),
                clones: OwnedClones::new(program),
            },
            copy: CopyRules::new(&program.declarations, &program.generics),
            emitted_parameters: EmittedParameters::new(program),
        }
    }

    pub fn argument_scope<'e>(
        &self,
        call: KeptCall<'e>,
        result: ResultScope,
    ) -> ArgumentScope<'_, 'p, 'e> {
        let outliving = result.outliving_value_to_walk(call);
        let argument = &call.argument.value;
        let drops = DropScope::of_an_argument(argument, call.call, self.lenders.program);
        ArgumentScope::new((call.argument, drops), outliving, self.lenders.parts)
    }

    pub fn lent_in<'e>(
        &self,
        parameter: &TypedBinder,
        scope: &ArgumentScope<'_, 'p, 'e>,
        result: ResultScope,
    ) -> Option<LentValue<'e>> {
        let locals = (scope.walked_locals(), scope.argument_locals());
        let owners = LocalOwners::of_a_call(&self.lenders, locals);
        let reached = KeptArgument::new(owners, scope, parameter)
            .temporary(&self.emitted_parameters, &WalkMemory::default())?;
        let kind = self.kind_of_kept(scope, result, reached.value());
        Some(LentValue::of(reached, kind))
    }

    fn kind_of_kept(
        &self,
        scope: &ArgumentScope,
        result: ResultScope,
        value: &TypedExpr,
    ) -> KeptValue {
        let walked = scope.walked_locals();
        if !walked.owns(value) {
            KeptValue::Temporary
        } else if let Some(place) = self.outliving_moved_place_name(walked, result, value) {
            KeptValue::MovedPlace(place)
        } else if scope.argument_locals().owns(value) {
            KeptValue::ArgumentLocal
        } else {
            KeptValue::LeftBlockLocal
        }
    }

    pub fn function_locals<'e>(&self, body: &'e TypedBlock) -> BoundLocals<'_, 'p, 'e> {
        BoundLocals::in_body(body, self.lenders.parts)
    }

    pub fn lent_from_function(
        &self,
        parameter: &TypedBinder,
        scope: &ArgumentScope<'_, 'p, 'p>,
        result: ResultScope<'_, 'p>,
    ) -> Option<LentValue<'p>> {
        let function_locals = result.function_locals()?;
        let owned_parameters = result.owned_parameters();
        let locals = (function_locals, scope.argument_locals());
        let owners = LocalOwners::of_a_function(&self.lenders, &owned_parameters, locals);
        let reached = KeptArgument::new(owners, scope, parameter)
            .temporary(&self.emitted_parameters, &WalkMemory::default())?;
        let value = reached.value();
        let search = OwnedParameterSearch {
            lent: self,
            bound: function_locals,
            owned_parameters: &owned_parameters,
            result,
        };
        if search.copies(parameter, value) {
            return None;
        }
        if let Some(kind) = search.kept_value(parameter, value) {
            return Some(LentValue::of(reached, kind));
        }
        if let Some(place) = self.outliving_moved_place_name(function_locals, result, value) {
            return Some(LentValue::of(reached, KeptValue::MovedPlace(place)));
        }
        Some(scope.dropped_in_function(reached, function_locals))
    }

    fn copied_into_local(&self, bound: &BoundLocals, value: &TypedExpr) -> bool {
        bound.owns(value) && self.copy.is_copy(&value.ty)
    }

    fn outliving_moved_place_name(
        &self,
        bound: &BoundLocals,
        result: ResultScope,
        place: &TypedExpr,
    ) -> Option<String> {
        let local = Self::first_moved_local(bound, place)?;
        let outlives = result.outlived_by(local, bound);
        outlives.then(|| self.lenders.program.bindings.get(local).name().to_string())
    }

    fn first_moved_local(bound: &BoundLocals, place: &TypedExpr) -> Option<BindingId> {
        let moved = Self::moved_local(place)?;
        match Self::moved_from(bound, place) {
            Some(earlier) => Self::first_moved_local(bound, earlier).or(Some(moved)),
            None => Some(moved),
        }
    }

    fn moved_from<'e>(bound: &BoundLocals<'_, '_, 'e>, place: &TypedExpr) -> Option<&'e TypedExpr> {
        match bound.of(place) {
            Some(BoundLocal::LoopBinder(binder)) => Some(binder.start),
            Some(BoundLocal::Whole(start, _)) => Some(start),
            _ => bound.owner(place),
        }
    }

    fn moved_local(place: &TypedExpr) -> Option<BindingId> {
        match place.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => Some(binding),
            _ => None,
        }
    }
}

struct OwnedParameterSearch<'w, 'b, 'p, 'e, 'o> {
    lent: &'w LentTemporary<'p>,
    bound: &'w BoundLocals<'b, 'p, 'e>,
    owned_parameters: &'w OwnedParameters,
    result: ResultScope<'o, 'p>,
}

impl OwnedParameterSearch<'_, '_, '_, '_, '_> {
    fn copies(&self, parameter: &TypedBinder, value: &TypedExpr) -> bool {
        self.lent.emitted_parameters.passes_by_copy(parameter)
            && self.matched_parameter(value).is_some()
    }

    fn kept_value(&self, callee_parameter: &TypedBinder, value: &TypedExpr) -> Option<KeptValue> {
        if self.lent.copied_into_local(self.bound, value) {
            return None;
        }
        if let Some(parameter) = self.matched_parameter(value) {
            let name = self.name_of(parameter);
            return Some(self.kept(self.direct_use(callee_parameter, name)));
        }
        let parameter = LentTemporary::first_moved_local(self.bound, value)
            .filter(|local| self.owned_parameters.binds(*local))?;
        let name = self.name_of(parameter);
        if self.moves_through_loop_binder(value) {
            return Some(self.kept(WrittenParameterUse::MovedIntoLocal(name)));
        }
        Some(self.kept(WrittenParameterUse::Itself(name)))
    }

    fn direct_use(&self, callee_parameter: &TypedBinder, name: String) -> WrittenParameterUse {
        if self.modes().changes(callee_parameter.binding) {
            WrittenParameterUse::Changed(name)
        } else {
            WrittenParameterUse::Itself(name)
        }
    }

    fn modes(&self) -> &ParameterModes {
        &self.lent.lenders.program.ownership.parameter_modes
    }

    fn kept(&self, parameter_use: WrittenParameterUse) -> KeptValue {
        self.result.kept_owned_parameter(parameter_use)
    }

    fn matched_parameter(&self, value: &TypedExpr) -> Option<BindingId> {
        let matched = match self.bound.of(value) {
            Some(BoundLocal::Whole(scrutinee, _) | BoundLocal::PartOf(scrutinee, _)) => scrutinee,
            _ => value,
        };
        let held = self.owned_parameters.hold(matched);
        held.then(|| matched.place_root()).flatten()
    }

    fn moves_through_loop_binder(&self, place: &TypedExpr) -> bool {
        if let Some(BoundLocal::LoopBinder(..)) = self.bound.of(place) {
            return true;
        }
        LentTemporary::moved_from(self.bound, place)
            .is_some_and(|earlier| self.moves_through_loop_binder(earlier))
    }

    fn name_of(&self, binding: BindingId) -> String {
        self.lent
            .lenders
            .program
            .bindings
            .get(binding)
            .name()
            .to_string()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::super::drop_point::DropPoint;
    use super::super::memory::Memory;
    use super::super::question::Question;
    use super::super::unwritten_references::UnwrittenReferences;
    use super::super::walk_memory::WalkMemory;
    use super::{ArgumentScope, KeptArgument, LentTemporary, LocalOwners};
    use crate::ownership::OwnershipChecker;
    use crate::ownership::call_result_sources::CallResultSources;
    use crate::ownership::kept_call::KeptCall;
    use crate::ownership::result_scope::ResultScope;
    use crate::typed_fixtures::TypedSource;
    use crate::types::owners::BuiltParts;
    use crate::types::{
        DefinitionTable, InstantiationReport, TypedBinder, TypedBodyItem, TypedDefinition,
        TypedExpr, TypedProgram,
    };

    #[derive(Default)]
    struct CountingMemory {
        answers: WalkMemory,
        visits: Rc<Cell<usize>>,
    }

    impl CountingMemory {
        fn counting(&self, answers: WalkMemory) -> Self {
            Self {
                answers,
                visits: Rc::clone(&self.visits),
            }
        }
    }

    impl Memory for CountingMemory {
        fn of_another_walk(&self) -> Self {
            self.counting(self.answers.of_another_walk())
        }

        fn of_the_walk_at(&self, point: &DropPoint) -> Self {
            self.counting(self.answers.of_the_walk_at(point))
        }

        fn answer_once<T>(
            &self,
            question: Question,
            follow: impl FnOnce() -> Option<T>,
        ) -> Option<T> {
            self.visits.set(self.visits.get() + 1);
            self.answers.answer_once(question, follow)
        }

        fn search_once<T>(
            &self,
            call: &TypedExpr,
            search: impl FnOnce() -> Option<T>,
        ) -> Option<T> {
            self.answers.search_once(call, search)
        }
    }

    type FollowedBy = for<'w, 'b, 'p, 'e> fn(
        (&LentTemporary<'p>, LocalOwners<'w, 'b, 'p, 'e>),
        (&'w ArgumentScope<'b, 'p, 'e>, &'w TypedBinder),
        &'w CountingMemory,
    );

    struct NestedArgument {
        argument: fn(usize) -> String,
        closure: &'static str,
        followed_by: FollowedBy,
    }

    impl NestedArgument {
        const DEPTH: usize = 6;
        const LINEAR_GROWTH: usize = 2;
        const QUADRATIC_GROWTH: usize = 4;

        fn of(argument: fn(usize) -> String) -> Self {
            Self {
                argument,
                closure: "hello",
                followed_by: |(lent, owners), (scope, parameter), memory| {
                    let reached = KeptArgument::new(owners, scope, parameter)
                        .temporary(&lent.emitted_parameters, memory);
                    assert!(reached.is_none());
                },
            }
        }

        fn of_a_closure_that_returns_it(argument: fn(usize) -> String) -> Self {
            Self {
                closure: "teller",
                ..Self::of(argument)
            }
        }

        fn searched_for_unwritten_references(argument: fn(usize) -> String) -> Self {
            Self {
                argument,
                closure: "hello",
                followed_by: |(_, owners), (scope, parameter), memory| {
                    let reads = owners.reads_in(scope.drops());
                    let source = scope.kept_by(parameter, 0);
                    let count = UnwrittenReferences::new(reads, memory).count_from(source);
                    assert_eq!(count, 0);
                },
            }
        }

        fn assert_growth_at_twice_the_depth(&self, growth: usize) {
            let [shallow, deep] = [Self::DEPTH, 2 * Self::DEPTH].map(|depth| self.visits(depth));
            assert!(shallow > 0);
            assert!(deep <= growth * shallow, "{shallow} visits grew to {deep}");
        }

        fn visits(&self, depth: usize) -> usize {
            let mut program = TypedSource::expand(&self.source(depth)).typed();
            let verdict = OwnershipChecker::check(&mut program, &InstantiationReport::default());
            assert!(!verdict.is_refused());
            self.visits_in(&program)
        }

        fn visits_in(&self, program: &TypedProgram) -> usize {
            let definitions = DefinitionTable::of(program);
            let parts = BuiltParts::new(program, &definitions);
            let lent = LentTemporary::new(program, CallResultSources::new(program), &parts);
            let call = Self::kept_call(program);
            let called = (definitions.called_function(call)).expect("the call names a function");
            let kept = KeptCall {
                call,
                argument: &called.arguments[0],
                outliving: call,
            };
            let scope = lent.argument_scope(kept, ResultScope::Statement);
            let locals = (scope.walked_locals(), scope.argument_locals());
            let owners = LocalOwners::of_a_call(&lent.lenders, locals);
            let memory = CountingMemory::default();
            let kept_by = (&scope, &called.lambda.params[0]);
            (self.followed_by)((&lent, owners), kept_by, &memory);
            memory.visits.get()
        }

        fn kept_call(program: &TypedProgram) -> &TypedExpr {
            (program.modules.iter())
                .flat_map(|module| &module.definitions)
                .filter(|definition| program.bindings.get(definition.binding).name() == "main")
                .filter_map(TypedDefinition::with_lambda)
                .flat_map(|(_, main)| &main.body.items)
                .find_map(|item| match item {
                    TypedBodyItem::Let(local, value)
                        if program.bindings.get(local.binding).name() == "f" =>
                    {
                        Some(value)
                    }
                    _ => None,
                })
                .expect("`main` binds the kept closure to `f`")
        }

        fn source(&self, depth: usize) -> String {
            let argument = (self.argument)(depth);
            format!(
                "(type same (fn ((ref str)) (ref str)))
                (defn same (text) text)
                (type pick (where ('a) (fn ((ref 'a str) (ref 'a str)) (ref 'a str))))
                (defn pick (a b) a)
                (defstruct (boxed a) :inner a)
                (defn hello ((name (ref str))) (fn () (println \"hi\" name)))
                (type teller (where ('a) (fn ((ref 'a str)) (fn () (ref 'a str)))))
                (defn teller (name) (fn () name))
                (defn main ()
                  (local y (str \"b\"))
                  (local f ({closure} {argument}))
                  (f)
                  (do))",
                closure = self.closure,
            )
        }

        fn nested(level: &str, depth: usize) -> String {
            let innermost = "(as-str y)".to_string();
            (0..depth).fold(innermost, |nested, _| level.replace('_', &nested))
        }

        fn deep_value_read_often(depth: usize) -> String {
            let value = Self::nested("(same _)", depth);
            let reads = (0..depth).fold("v".to_string(), |read, _| format!("(pick v {read})"));
            format!("(let (v {value}) {reads})")
        }

        fn locals_read_twice(first: &str, read: &str, depth: usize) -> String {
            let bindings: String = (1..=depth)
                .map(|index| {
                    let twice = read.replace('_', &format!("v{}", index - 1));
                    format!(" v{index} {twice}")
                })
                .collect();
            format!("(let (v0 {first}{bindings}) v{depth})")
        }
    }

    #[test]
    fn a_call_with_a_written_tie_follows_its_argument_once() {
        let argument = |depth| NestedArgument::nested("(same _)", depth);
        NestedArgument::of(argument)
            .assert_growth_at_twice_the_depth(NestedArgument::LINEAR_GROWTH);
    }

    #[test]
    fn a_template_follows_its_argument_once() {
        let argument = |depth| NestedArgument::nested("(trim _)", depth);
        NestedArgument::of(argument)
            .assert_growth_at_twice_the_depth(NestedArgument::LINEAR_GROWTH);
    }

    #[test]
    fn an_if_between_calls_follows_each_choice_once() {
        let argument = |depth| NestedArgument::nested("(same (if (= 1 1) _ \"k\"))", depth);
        NestedArgument::of(argument)
            .assert_growth_at_twice_the_depth(NestedArgument::LINEAR_GROWTH);
    }

    #[test]
    fn a_template_that_drops_its_argument_early_is_searched_once() {
        let argument =
            |depth| NestedArgument::nested("(same (unwrap (get (hash-map 1 _) 1)))", depth);
        NestedArgument::of(argument)
            .assert_growth_at_twice_the_depth(NestedArgument::QUADRATIC_GROWTH);
    }

    #[test]
    fn a_local_that_a_call_reads_twice_is_followed_once() {
        let argument = |depth| NestedArgument::locals_read_twice("(as-str y)", "(pick _ _)", depth);
        NestedArgument::of(argument)
            .assert_growth_at_twice_the_depth(NestedArgument::LINEAR_GROWTH);
    }

    #[test]
    fn a_local_that_an_if_reads_twice_is_followed_once() {
        let argument =
            |depth| NestedArgument::locals_read_twice("(as-str y)", "(if (= 1 1) _ _)", depth);
        NestedArgument::of(argument)
            .assert_growth_at_twice_the_depth(NestedArgument::LINEAR_GROWTH);
    }

    #[test]
    fn a_struct_field_that_an_if_reads_twice_is_followed_once() {
        let argument = |depth| {
            NestedArgument::locals_read_twice(
                "(:inner (->boxed :inner (as-str y)))",
                "(if (= 1 1) _ _)",
                depth,
            )
        };
        NestedArgument::of(argument)
            .assert_growth_at_twice_the_depth(NestedArgument::LINEAR_GROWTH);
    }

    #[test]
    fn a_pair_that_an_if_reads_twice_is_followed_once() {
        let argument = |depth| {
            let pair = "(pair (as-str y) (as-str y))";
            let read_twice = NestedArgument::locals_read_twice(pair, "(if (= 1 1) _ _)", depth);
            format!("(first {read_twice})")
        };
        NestedArgument::of(argument)
            .assert_growth_at_twice_the_depth(NestedArgument::LINEAR_GROWTH);
    }

    #[test]
    fn a_deep_value_is_followed_once_for_all_reads_of_its_local() {
        NestedArgument::of_a_closure_that_returns_it(NestedArgument::deep_value_read_often)
            .assert_growth_at_twice_the_depth(NestedArgument::LINEAR_GROWTH);
    }

    #[test]
    fn a_local_read_twice_is_searched_once_for_an_unwritten_reference() {
        let argument = |depth| NestedArgument::locals_read_twice("(as-str y)", "(pick _ _)", depth);
        NestedArgument::searched_for_unwritten_references(argument)
            .assert_growth_at_twice_the_depth(NestedArgument::LINEAR_GROWTH);
    }
}
