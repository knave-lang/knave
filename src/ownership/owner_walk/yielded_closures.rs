use std::ops::ControlFlow;
use std::rc::Rc;

use super::call_budget::CallBudget;
use super::call_scope::{CallScope, ScopedClosure, ScopedValue};
use super::closure_visit::ClosureVisit;
use super::declared_paths::DeclaredPaths;
use super::entered_calls::EnteredCalls;
use super::passed_parts::PassedParts;
use super::scoped_call::ScopedCall;
use super::value_part::ValuePart;
use super::value_sources::ValueSources;
use super::walk_memory::WalkMemory;
use crate::core::BindingId;
use crate::types::{
    ProgramDefinitions, ReturnedValues, Type, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

pub(super) struct YieldedClosures<'p> {
    program: &'p TypedProgram,
    sources: ValueSources<'p>,
    calls: EnteredCalls<'p>,
    budget: CallBudget,
}

impl<'p> YieldedClosures<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            sources: ValueSources::new(program),
            calls: EnteredCalls::default(),
            budget: CallBudget::default(),
        }
    }

    pub(super) fn visit(
        &self,
        yielding: &ScopedValue<'p>,
        visit: &mut ClosureVisit<'_, 'p>,
    ) -> ControlFlow<()> {
        (self.chosen_by(yielding).iter()).try_for_each(|chosen| self.visit_chosen(chosen, visit))
    }

    fn chosen_by(&self, value: &ScopedValue<'p>) -> Vec<ScopedValue<'p>> {
        let chosen = ReturnedValues::new(self.program).of_value(value.value);
        (chosen.into_iter())
            .map(|chosen| ScopedValue::whole(chosen, &value.scope).with_part(value.part.clone()))
            .collect()
    }

    fn visit_chosen(
        &self,
        chosen: &ScopedValue<'p>,
        visit: &mut ClosureVisit<'_, 'p>,
    ) -> ControlFlow<()> {
        if let Some(call) = ScopedCall::written_as(chosen) {
            return self.visit_call(&call, visit);
        }
        if let Some(closure) = ScopedClosure::written_as(chosen.value, &chosen.scope) {
            return (visit.on_closure)(closure);
        }
        if let Some(bound) = chosen.bound_value() {
            return self.visit_bound(&bound, visit);
        }
        self.visit_each(&self.sources.of(chosen), visit)
    }

    fn visit_bound(
        &self,
        bound: &ScopedValue<'p>,
        visit: &mut ClosureVisit<'_, 'p>,
    ) -> ControlFlow<()> {
        if visit.memory.includes_bound_value(bound) {
            return ControlFlow::Continue(());
        }
        visit.memory.record_bound_value(bound);
        self.visit(bound, visit)
    }

    fn visit_each(
        &self,
        values: &[ScopedValue<'p>],
        visit: &mut ClosureVisit<'_, 'p>,
    ) -> ControlFlow<()> {
        (values.iter()).try_for_each(|value| self.visit(value, visit))
    }

    fn visit_call(
        &self,
        call: &ScopedCall<'p>,
        visit: &mut ClosureVisit<'_, 'p>,
    ) -> ControlFlow<()> {
        if !call.value.may_hold_a_closure() {
            return ControlFlow::Continue(());
        }
        let entered = (self.calls).by_call(&call.value.with_part(ValuePart::default()), || {
            self.entered_by(call)
        });
        if entered.is_empty() {
            return self.visit_passed(call, visit);
        }
        (entered.iter()).try_for_each(|entered| self.visit_result(entered, call, visit))
    }

    fn visit_result(
        &self,
        entered: &Rc<CallScope<'p>>,
        call: &ScopedCall<'p>,
        visit: &mut ClosureVisit<'_, 'p>,
    ) -> ControlFlow<()> {
        let part = &call.value.part;
        if visit.memory.includes_call(entered, part) || !self.budget.take_call() {
            return ControlFlow::Continue(());
        }
        visit.memory.record_call(entered, part);
        (entered.result().into_iter())
            .try_for_each(|result| self.visit(&result.with_part(part.clone()), visit))
    }

    fn visit_passed(
        &self,
        call: &ScopedCall<'p>,
        visit: &mut ClosureVisit<'_, 'p>,
    ) -> ControlFlow<()> {
        let types = DeclaredPaths::new(self.program);
        let passed = (self.signature_of(call.callee.value))
            .and_then(|signature| PassedParts::through(signature, &types, &call.value.part));
        let parts = passed.map_or_else(Vec::new, |passed| passed.of_each_argument());
        self.visit_each(&call.argument_parts(parts), visit)
    }

    fn signature_of(&self, callee: &'p TypedExpr) -> Option<&'p Type> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function, _)) => {
                let function = ProgramDefinitions::new(self.program).find(*function)?;
                Some(&function.scheme.body)
            }
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                let inline = self.program.template_borrows.inline();
                Some(&inline.carried_scheme(template)?.body)
            }
            _ => None,
        }
    }

    fn entered_by(&self, call: &ScopedCall<'p>) -> Vec<Rc<CallScope<'p>>> {
        let called = self.called_by(&call.callee);
        if called.is_empty() {
            return Vec::new();
        }
        let passed: Vec<ScopedValue<'p>> = (call.arguments().into_iter())
            .map(|argument| self.source_of(argument))
            .collect();
        (called.iter())
            .filter_map(|called| called.called_with(passed.clone(), &call.value.scope))
            .collect()
    }

    fn source_of(&self, passed: ScopedValue<'p>) -> ScopedValue<'p> {
        if passed.is_a_function()
            && let Some(only) = self.only_closure(&passed)
        {
            return only.as_value();
        }
        self.behind_locals(passed)
    }

    fn behind_locals(&self, read: ScopedValue<'p>) -> ScopedValue<'p> {
        match self.chosen_by(&read).as_slice() {
            [only] => {
                (only.bound_value()).map_or_else(|| only.clone(), |bound| self.behind_locals(bound))
            }
            _ => read,
        }
    }

    fn called_by(&self, callee: &ScopedValue<'p>) -> Vec<ScopedClosure<'p>> {
        match &callee.value.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function, _)) => {
                (self.definition_called(*function, callee).into_iter()).collect()
            }
            _ => self.every_closure(callee),
        }
    }

    fn definition_called(
        &self,
        function: BindingId,
        callee: &ScopedValue<'p>,
    ) -> Option<ScopedClosure<'p>> {
        let definition = ProgramDefinitions::new(self.program).find(function)?;
        let scope = callee.scope.of_called(definition, &callee.value.ty);
        ScopedClosure::written_as(&definition.value, &scope)
    }

    #[cfg(test)]
    pub(super) fn followed_calls(&self) -> usize {
        self.budget.followed()
    }

    fn only_closure(&self, value: &ScopedValue<'p>) -> Option<ScopedClosure<'p>> {
        let mut found = self.closures_until(value, |found| found.len() > 1);
        let only = found.pop();
        only.filter(|_| found.is_empty())
    }

    fn every_closure(&self, value: &ScopedValue<'p>) -> Vec<ScopedClosure<'p>> {
        self.closures_until(value, |_| false)
    }

    fn closures_until(
        &self,
        value: &ScopedValue<'p>,
        is_answered: impl Fn(&[ScopedClosure<'p>]) -> bool,
    ) -> Vec<ScopedClosure<'p>> {
        let mut found: Vec<ScopedClosure<'p>> = Vec::new();
        let mut collect = |closure: ScopedClosure<'p>| {
            if !found.iter().any(|known| known.is_same(&closure)) {
                found.push(closure);
            }
            if is_answered(&found) {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        };
        let mut visit = ClosureVisit {
            memory: &WalkMemory::default(),
            on_closure: &mut collect,
        };
        let _ = self.visit(value, &mut visit);
        found
    }
}

#[cfg(test)]
mod tests {
    use super::YieldedClosures;
    use crate::ownership::owner_walk::call_scope::{CallScope, ScopedValue};
    use crate::ownership::owner_walk::value_part::ValuePart;
    use crate::types::{Type, TypedProgramFixture};

    struct ChainFixture {
        program: TypedProgramFixture,
    }

    impl ChainFixture {
        const LINKS: usize = 20;
        const CLOSURE: &str = "(fn () 1)";

        fn passing(argument: &str) -> Self {
            Self::starting_with(Self::CLOSURE, argument)
        }

        fn starting_with(start: &str, argument: &str) -> Self {
            let links: String = (1..=Self::LINKS)
                .map(|link| {
                    let next = format!("(link-{} {argument} (+ n 1))", link - 1);
                    format!("(defn link-{link} (x n) (if (> (len (vec 1)) 0) {next} {next}))")
                })
                .collect();
            let last = Self::LINKS;
            Self {
                program: TypedProgramFixture::new(&format!(
                    "(defn link-0 (x n) x)
                    {links}
                    (defn chained () (local g (link-{last} {start} 1)) 1)
                    (defn main ())"
                )),
            }
        }

        fn calls_and_closures(&self) -> (usize, usize) {
            let closures = YieldedClosures::new(self.program.program());
            let scope = CallScope::of(self.program.definition("chained"));
            let chained = ScopedValue::whole(self.program.last_let_value("chained"), &scope);
            let yielded = closures.every_closure(&chained).len();
            (closures.followed_calls(), yielded)
        }
    }

    #[test]
    fn each_function_of_a_chain_with_two_equal_calls_is_followed_once() {
        for argument in ["x", "(do x)", "(unwrap (some x))", "(if (> n 0) x x)"] {
            let followed = ChainFixture::passing(argument).calls_and_closures();
            assert_eq!(followed, (ChainFixture::LINKS + 1, 1), "{argument}");
        }
    }

    #[test]
    fn a_chain_that_passes_a_holder_on_is_followed_once() {
        let chain = ChainFixture::starting_with("(some (fn () 1))", "x");
        assert_eq!(chain.calls_and_closures(), (ChainFixture::LINKS + 1, 1));
    }

    #[test]
    fn a_part_beside_the_only_closure_of_a_holder_yields_none() {
        let program = TypedProgramFixture::new(
            "(defstruct (duo f g) :left f :right g)
            (defn same (x) x)
            (defn paired () (local held (same (->duo (fn () 1) 2))) 1)
            (defn main ())",
        );
        let scope = CallScope::of(program.definition("paired"));
        let held = ScopedValue::whole(program.last_let_value("paired"), &scope);
        let Type::Named(duo, _) = held.value.ty else {
            panic!("the local holds a struct");
        };
        let closures = YieldedClosures::new(program.program());
        let yielded = [0, 1].map(|position| {
            let part = ValuePart::held_by(duo, position);
            closures.every_closure(&held.with_part(part)).len()
        });
        assert_eq!(yielded, [1, 0]);
    }
}
