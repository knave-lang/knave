use std::cell::RefCell;
use std::ops::ControlFlow;
use std::rc::Rc;

use super::call_scope::{CallScope, ScopedClosure, ScopedValue};
use super::closure_visit::ClosureVisit;
use super::walk_memory::WalkMemory;
use super::yielded_closures::YieldedClosures;
use crate::core::BindingId;
use crate::types::{GenericId, Type};

pub(super) struct OwnerSearch<'s, 'p> {
    moving: &'s [GenericId],
    closures: YieldedClosures<'s, 'p>,
    memory: WalkMemory<'p>,
    asked: RefCell<Vec<ScopedClosure<'p>>>,
}

impl<'s, 'p> OwnerSearch<'s, 'p> {
    pub(super) fn new(closures: YieldedClosures<'s, 'p>, moving: &'s [GenericId]) -> Self {
        Self {
            moving,
            closures,
            memory: WalkMemory::default(),
            asked: RefCell::default(),
        }
    }

    pub(super) fn reaches_local(&self, binding: BindingId, scope: &Rc<CallScope<'p>>) -> bool {
        scope.type_of(binding).is_some_and(|ty| {
            self.is_in_type(&ty)
                || ty.holds_function()
                    && (scope.value_of(binding)).is_some_and(|value| self.reaches_value(&value))
        })
    }

    pub(super) fn reaches_value(&self, value: &ScopedValue<'p>) -> bool {
        let mut visit = ClosureVisit {
            memory: &self.memory,
            on_closure: &mut |closure| self.ask_about(closure),
        };
        self.closures.visit(value, &mut visit).is_break()
    }

    fn ask_about(&self, closure: ScopedClosure<'p>) -> ControlFlow<()> {
        if self.has_asked_about(&closure) {
            return ControlFlow::Continue(());
        }
        self.asked.borrow_mut().push(closure.clone());
        if self.is_moved_into(&closure) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }

    fn has_asked_about(&self, closure: &ScopedClosure<'p>) -> bool {
        (self.asked.borrow().iter()).any(|asked| asked.is_same(closure))
    }

    fn is_moved_into(&self, closure: &ScopedClosure<'p>) -> bool {
        let captures = closure.lambda.facts.moved_capture_bindings();
        (captures.into_iter()).any(|captured| self.reaches_local(captured, &closure.scope))
    }

    fn is_in_type(&self, ty: &Type) -> bool {
        match ty {
            Type::Function(..) => false,
            _ if ty.holds_function() => ty.parts().into_iter().any(|part| self.is_in_type(part)),
            _ => (self.moving.iter())
                .any(|owner| ty.holds_outside_references(&Type::Generic(*owner))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::OwnerSearch;
    use crate::ownership::held_closures::CallSignatures;
    use crate::ownership::kind_sources::KindSources;
    use crate::ownership::kinds::ClosureKinds;
    use crate::ownership::owner_walk::call_budget::CallBudget;
    use crate::ownership::owner_walk::call_scope::{CallScope, ScopedValue};
    use crate::ownership::owner_walk::yielded_closures::YieldedClosures;
    use crate::typed_fixtures::TypedProgramFixture;
    use crate::types::TypedProgram;

    struct GrowingChain {
        program: TypedProgramFixture,
    }

    impl GrowingChain {
        const LINKS: usize = 22;
        const CALLS_OF_LOCALS: usize = 3 * (Self::LINKS - 1);
        const CLOSURES_OF_BRANCHES: usize = 2 * Self::LINKS + 1;
        const TAKING: &str = "(fn () (own b))";
        const FREE: &str = "(fn () 1)";
        const TAKING_ANOTHER_VALUE: &str = "(fn () (own numbers))";

        fn of_functions(innermost: &str) -> Self {
            let links: String = (1..=Self::LINKS)
                .map(|link| {
                    let next = link - 1;
                    format!(
                        "(defn link-{link} (x c) (if c (link-{next} (fn () (x)) c) (link-{next} x c)))"
                    )
                })
                .collect();
            let last = Self::LINKS;
            Self::chosen(
                &format!("(defn link-0 (x c) x) {links}"),
                &format!("(local g (link-{last} {innermost} c))"),
            )
        }

        fn of_locals(innermost: &str) -> Self {
            let wrapped: String = (1..=Self::LINKS)
                .map(|link| format!("(local g-{link} (wrap g-{} c))", link - 1))
                .collect();
            Self::chosen(
                "(defn wrap (x c) (if c (fn () (x)) x))",
                &format!("(local g-0 {innermost}) {wrapped}"),
            )
        }

        fn of_branches(innermost: &str) -> Self {
            let branches: String = (1..=Self::LINKS)
                .map(|link| {
                    let next = link - 1;
                    format!("(local g-{link} (if c (fn () (own g-{next})) (fn () (own g-{next}))))")
                })
                .collect();
            Self::chosen("", &format!("(local g-0 {innermost}) {branches}"))
        }

        fn of_equal_branches(innermost: &str) -> Self {
            let choices: String = (1..=Self::LINKS)
                .map(|link| {
                    let next = link - 1;
                    format!("(local g-{link} (if c g-{next} g-{next}))")
                })
                .collect();
            Self::chosen("", &format!("(local g-0 {innermost}) {choices}"))
        }

        fn chosen(functions: &str, locals: &str) -> Self {
            let mut program = TypedProgramFixture::new(&format!(
                "(defn own (x) (local y x) 1)
                {functions}
                (defn chained (b c) (local numbers (vec 1)) {locals} 1)
                (defn main ())"
            ));
            Self::settle_captures(program.program_mut());
            Self { program }
        }

        fn settle_captures(program: &mut TypedProgram) {
            let mut modules = std::mem::take(&mut program.modules);
            ClosureKinds::new(KindSources::of(program, &modules)).run(&mut modules);
            program.modules = modules;
        }

        fn finds_an_owner_after(&self) -> (bool, usize) {
            self.searched(|search| search.closures.followed_calls())
        }

        fn finds_an_owner_after_closures(&self) -> (bool, usize) {
            self.searched(|search| search.asked.borrow().len())
        }

        fn finds_an_owner_after_locals(&self) -> (bool, usize) {
            self.searched(|search| search.memory.followed_locals())
        }

        fn searched(&self, count: impl Fn(&OwnerSearch<'_, '_>) -> usize) -> (bool, usize) {
            let chained = self.program.definition("chained");
            let moving = [chained.scheme.params[0].id];
            let program = self.program.program();
            let signatures = CallSignatures::of(&program.modules, &program.templates.borrows);
            let search = OwnerSearch::new(YieldedClosures::new(program, &signatures), &moving);
            let last = self.program.last_let_value("chained");
            let is_found = search.reaches_value(&ScopedValue::whole(last, &CallScope::of(chained)));
            (is_found, count(&search))
        }
    }

    #[test]
    fn a_chain_of_functions_is_followed_to_the_first_closure_that_took_the_owner() {
        let chain = GrowingChain::of_functions(GrowingChain::TAKING);
        assert_eq!(
            chain.finds_an_owner_after(),
            (true, GrowingChain::LINKS + 1)
        );
    }

    #[test]
    fn a_chain_of_functions_without_an_owner_is_followed_up_to_the_maximum() {
        let chain = GrowingChain::of_functions(GrowingChain::FREE);
        let maximum = CallBudget::MAXIMUM_FOLLOWED;
        assert_eq!(chain.finds_an_owner_after(), (false, maximum));
    }

    #[test]
    fn a_chain_of_locals_is_followed_a_linear_number_of_times_to_its_owner() {
        let chain = GrowingChain::of_locals(GrowingChain::TAKING);
        assert_eq!(
            chain.finds_an_owner_after(),
            (true, GrowingChain::CALLS_OF_LOCALS)
        );
    }

    #[test]
    fn a_chain_of_locals_without_an_owner_is_followed_a_linear_number_of_times() {
        let chain = GrowingChain::of_locals(GrowingChain::FREE);
        assert_eq!(
            chain.finds_an_owner_after(),
            (false, GrowingChain::CALLS_OF_LOCALS)
        );
    }

    #[test]
    fn a_chain_of_branches_asks_about_each_closure_once() {
        let chain = GrowingChain::of_branches(GrowingChain::TAKING_ANOTHER_VALUE);
        assert_eq!(
            chain.finds_an_owner_after_closures(),
            (false, GrowingChain::CLOSURES_OF_BRANCHES)
        );
    }

    #[test]
    fn a_chain_of_equal_branches_follows_each_local_once() {
        let chain = GrowingChain::of_equal_branches(GrowingChain::FREE);
        assert_eq!(
            chain.finds_an_owner_after_locals(),
            (false, GrowingChain::LINKS)
        );
    }

    #[test]
    fn each_part_that_is_read_from_one_local_is_followed() {
        let locals = format!(
            "(local held (->duo {} {})) (local g (if c (:left held) (:right held)))",
            GrowingChain::FREE,
            GrowingChain::TAKING
        );
        let chosen = GrowingChain::chosen("(defstruct (duo f g) :left f :right g)", &locals);
        assert!(chosen.finds_an_owner_after_locals().0);
    }

    #[test]
    fn each_function_that_a_branch_chooses_is_followed_to_its_result() {
        let locals = format!(
            "(local make (if c (fn () {}) (fn () {}))) (local g (make))",
            GrowingChain::FREE,
            GrowingChain::TAKING
        );
        let made = GrowingChain::chosen("", &locals);
        assert_eq!(made.finds_an_owner_after(), (true, 2));
    }

    #[test]
    fn a_whole_holder_from_a_call_reaches_the_owner_of_a_closure_it_holds() {
        let holding = |held: &str| {
            let holder = format!("(local held (pair (fn () 1) {held}))");
            GrowingChain::chosen("", &holder).finds_an_owner_after().0
        };
        assert_eq!(
            [GrowingChain::TAKING, GrowingChain::FREE].map(holding),
            [true, false]
        );
    }
}
