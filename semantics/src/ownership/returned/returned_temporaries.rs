use rustc_hash::{FxHashMap, FxHashSet};

use super::computed_values::ComputedValues;
use super::temporary_holders::TemporaryHolders;
use crate::core::BindingId;
use crate::diagnostic::Diagnostics;
use crate::ownership::call_ties::CallTies;
use crate::ownership::dropped_value::DroppedValue;
use crate::ownership::problems::OwnershipProblems;
use crate::ownership::result_ties::ResultTies;
use crate::types::owners::BuiltParts;
use crate::types::{
    Borrow, DefinitionTable, PassedCall, ProgramDefinitions, Type, TypedArgument, TypedDefinition,
    TypedExpr, TypedExprKind, TypedLeaf, TypedProgram, TypedStructExpr,
};

pub struct ReturnedTemporaries<'p> {
    program: &'p TypedProgram,
    ties: ResultTies<'p>,
    computed: ComputedValues<'p>,
    bound: FxHashMap<BindingId, &'p TypedExpr>,
}

impl<'p> ReturnedTemporaries<'p> {
    pub fn check(mut program: TypedProgram) -> Result<TypedProgram, Diagnostics> {
        let mut problems = ReturnedTemporaries::of(&program).problems();
        if problems.is_empty() {
            return Ok(program);
        }
        problems.extend(std::mem::take(&mut program.warnings));
        Err(problems)
    }

    fn of(program: &'p TypedProgram) -> Self {
        Self {
            program,
            ties: ResultTies::new(program),
            computed: ComputedValues::new(program),
            bound: ProgramDefinitions::new(program)
                .judged_of_user()
                .flat_map(|definition| definition.value.let_bindings())
                .map(|(binder, bound)| (binder.binding, bound))
                .collect(),
        }
    }

    fn problems(&self) -> Diagnostics {
        let definitions = DefinitionTable::of(self.program);
        let parts = BuiltParts::new(self.program, &definitions);
        let holders = TemporaryHolders::new(self.program, &parts);
        ProgramDefinitions::new(self.program)
            .judged_of_user()
            .filter(|definition| self.is_emitted(definition))
            .flat_map(|definition| {
                (self.returned_by(definition).into_iter())
                    .chain(holders.lent_to_results_in(definition))
            })
            .map(|temporary| DroppedValue::Temporary(temporary.span))
            .map(|dropped| OwnershipProblems::local_borrow(dropped.span(), &dropped))
            .collect()
    }

    fn is_emitted(&self, definition: &TypedDefinition) -> bool {
        !(self.program.ownership.reach.unreached).include(definition.binding)
    }

    fn returned_by(&self, definition: &'p TypedDefinition) -> Vec<&'p TypedExpr> {
        let has_one_type = definition.scheme.params.is_empty();
        (definition.with_lambda())
            .filter(|_| has_one_type)
            .and_then(|(_, lambda)| lambda.body.tail())
            .map(|result| ReturnedWalk::of(self).temporaries_of(result))
            .unwrap_or_default()
    }

    fn dropped(&self, lent: &'p TypedExpr) -> Option<&'p TypedExpr> {
        Some(lent).filter(|value| {
            !self.program.type_holds_borrow(&value.ty)
                && !Self::is_or_stores_a_text_view(&value.ty)
                && self.computed.include(value)
        })
    }

    fn is_or_stores_a_text_view(ty: &Type) -> bool {
        ty.is_held_as_view() || ty.parts().into_iter().any(Self::is_or_stores_a_text_view)
    }
}

struct ReturnedWalk<'w, 'p> {
    returned: &'w ReturnedTemporaries<'p>,
    followed: FxHashSet<BindingId>,
    temporaries: Vec<&'p TypedExpr>,
}

impl<'w, 'p> ReturnedWalk<'w, 'p> {
    fn of(returned: &'w ReturnedTemporaries<'p>) -> Self {
        Self {
            returned,
            followed: FxHashSet::default(),
            temporaries: Vec::new(),
        }
    }

    fn temporaries_of(mut self, result: &'p TypedExpr) -> Vec<&'p TypedExpr> {
        self.follow(result);
        self.temporaries
    }

    fn follow(&mut self, value: &'p TypedExpr) {
        if self.returned.program.type_holds_borrow(&value.ty) {
            self.follow_a_borrower(value);
        }
    }

    fn follow_a_borrower(&mut self, value: &'p TypedExpr) {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.follow_a_name(*binding),
            TypedExprKind::Borrow(_, lent) => self.collect_if_dropped(lent),
            TypedExprKind::Call(callee, arguments) => {
                self.follow_a_call(PassedCall { callee, arguments });
            }
            TypedExprKind::Struct(TypedStructExpr::New(_, fields)) => {
                self.follow_each(fields.iter().map(|(_, field)| field));
            }
            TypedExprKind::Variant(_, payloads, _) => self.follow_each(payloads),
            TypedExprKind::Control(control) => self.follow_each(control.results()),
            _ => {}
        }
    }

    fn follow_each(&mut self, values: impl IntoIterator<Item = &'p TypedExpr>) {
        for value in values {
            self.follow(value);
        }
    }

    fn follow_a_name(&mut self, binding: BindingId) {
        if self.followed.insert(binding) {
            self.follow_each(self.returned.bound.get(&binding).copied());
        }
    }

    fn follow_a_call(&mut self, call: PassedCall<'p>) {
        let Some(ties) = self.returned.ties.of(call) else {
            return;
        };
        for (position, argument) in call.arguments.iter().enumerate() {
            if ties.tie_at(position).is_some() {
                self.follow_an_argument(argument);
            }
        }
    }

    fn follow_an_argument(&mut self, argument: &'p TypedArgument) {
        match argument.borrow {
            Borrow::Shared => self.collect_if_dropped(&argument.value),
            Borrow::None | Borrow::Passthrough if argument.value.ty.is_reference() => {
                self.follow(&argument.value);
            }
            _ => {}
        }
    }

    fn collect_if_dropped(&mut self, lent: &'p TypedExpr) {
        self.temporaries.extend(self.returned.dropped(lent));
    }
}

#[cfg(test)]
mod tests {
    use super::ReturnedTemporaries;
    use crate::ownership::OwnershipChecker;
    use crate::typed_fixtures::TypedSource;
    use crate::types::{InstantiationReport, TypedProgram};

    struct ReturnedFixture;

    impl ReturnedFixture {
        const TEMPORARY_BESIDE_A_NUMBER: &str = "
            (defn tidy (s) (trim s))
            (defn labelled ((x int)) (pair x (tidy (as-str (str \"a\" 1)))))
            (defn main () (println (first (labelled 1))))";

        const TEMPORARY_BESIDE_ANY_VALUE: &str = "
            (defn tidy (s) (trim s))
            (defn labelled (x) (pair x (tidy (as-str (str \"a\" 1)))))
            (defn main ()
              (println (first (labelled 1)))
              (println (first (labelled \"b\"))))";

        const TEMPORARY_READ_TWICE_BY_EACH_NAME: &str = "
            (defn tidy (s) (trim s))
            (defn pick ((a (ref str)) (b (ref str))) (if (> (len a) 1) a b))
            (defn chosen ((n int))
              (let (a (tidy (as-str (str \"a\" n))) b (pick a a) c (pick b b) d (pick c c)) d))
            (defn main () (println (chosen 1)))";

        fn problem_count(source: &str) -> usize {
            ReturnedTemporaries::of(&Self::owned(source))
                .problems()
                .into_iter()
                .count()
        }

        fn owned(source: &str) -> TypedProgram {
            let mut program = TypedSource::expand(source).typed();
            OwnershipChecker::waived(&mut program, &InstantiationReport::default());
            program
        }
    }

    #[test]
    fn a_returned_temporary_of_a_function_of_one_type_is_a_problem() {
        let source = ReturnedFixture::TEMPORARY_BESIDE_A_NUMBER;
        assert_eq!(ReturnedFixture::problem_count(source), 1);
    }

    #[test]
    fn a_returned_temporary_of_a_function_of_any_type_is_left_to_rustc() {
        let source = ReturnedFixture::TEMPORARY_BESIDE_ANY_VALUE;
        assert_eq!(ReturnedFixture::problem_count(source), 0);
    }

    #[test]
    fn a_name_that_the_result_reads_many_times_is_followed_once() {
        let source = ReturnedFixture::TEMPORARY_READ_TWICE_BY_EACH_NAME;
        assert_eq!(ReturnedFixture::problem_count(source), 1);
    }
}
