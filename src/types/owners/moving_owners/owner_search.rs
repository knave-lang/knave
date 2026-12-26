use std::cell::RefCell;
use std::ops::ControlFlow;
use std::rc::Rc;

use super::call_scope::{CallScope, ScopedClosure, ScopedValue};
use super::closure_visit::ClosureVisit;
use super::visited_calls::VisitedCalls;
use super::yielded_closures::YieldedClosures;
use crate::core::BindingId;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::TypedProgram;

pub(super) struct OwnerSearch<'s, 'p> {
    moving: &'s [GenericId],
    closures: YieldedClosures<'p>,
    visited: VisitedCalls<'p>,
    asked: RefCell<Vec<ScopedClosure<'p>>>,
}

impl<'s, 'p> OwnerSearch<'s, 'p> {
    pub(super) fn new(program: &'p TypedProgram, moving: &'s [GenericId]) -> Self {
        Self {
            moving,
            closures: YieldedClosures::new(program),
            visited: VisitedCalls::default(),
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
            visited: &self.visited,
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
    use std::rc::Rc;

    use super::OwnerSearch;
    use crate::core::BindingId;
    use crate::source::Span;
    use crate::types::owners::moving_owners::call_scope::{CallScope, ScopedValue};
    use crate::types::owners::moving_owners::entered_calls::EnteredCalls;
    use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf};
    use crate::types::typed_program_fixture::TypedProgramFixture;

    struct GrowingChain {
        program: TypedProgramFixture,
    }

    impl GrowingChain {
        const LINKS: usize = 20;
        const CALLS_OF_LOCALS: usize = 3 * (Self::LINKS - 1);
        const CLOSURES_OF_BRANCHES: usize = 2 * Self::LINKS + 1;
        const TAKING: &str = "(fn () (own b))";
        const FREE: &str = "(fn () 1)";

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
                    format!("(local g-{link} (if c (fn () (g-{next})) (fn () (g-{next}))))")
                })
                .collect();
            Self::chosen("", &format!("(local g-0 {innermost}) {branches}"))
        }

        fn chosen(functions: &str, locals: &str) -> Self {
            let mut program = TypedProgramFixture::new(&format!(
                "(defn own (x) (local y x) 1)
                {functions}
                (defn chained (b c) {locals} 1)
                (defn main ())"
            ));
            let modules = program.program_mut().modules.iter_mut();
            for definition in modules.flat_map(|module| &mut module.definitions) {
                Self::move_captures(&mut definition.value);
            }
            Self { program }
        }

        fn move_captures(expr: &mut TypedExpr) {
            for child in expr.children_mut() {
                Self::move_captures(child);
            }
            let used = Self::used_locals(expr);
            if let TypedExprKind::Fn(lambda) = &mut expr.kind
                && lambda.params.is_empty()
            {
                Rc::make_mut(lambda).facts.moved_captures = used;
            }
        }

        fn used_locals(expr: &TypedExpr) -> Vec<(BindingId, Span)> {
            match &expr.kind {
                TypedExprKind::Leaf(TypedLeaf::Local(binding)) => vec![(*binding, expr.span)],
                _ => (expr.children().into_iter())
                    .flat_map(Self::used_locals)
                    .collect(),
            }
        }

        fn finds_an_owner_after(&self) -> (bool, usize) {
            self.searched(|search| search.closures.followed_calls())
        }

        fn finds_an_owner_after_closures(&self) -> (bool, usize) {
            self.searched(|search| search.asked.borrow().len())
        }

        fn searched(&self, count: impl Fn(&OwnerSearch<'_, '_>) -> usize) -> (bool, usize) {
            let chained = self.program.definition("chained");
            let moving = [chained.scheme.params[0].id];
            let search = OwnerSearch::new(self.program.program(), &moving);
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
        let maximum = EnteredCalls::MAXIMUM_FOLLOWED;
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
        let chain = GrowingChain::of_branches(GrowingChain::FREE);
        assert_eq!(
            chain.finds_an_owner_after_closures(),
            (false, GrowingChain::CLOSURES_OF_BRANCHES)
        );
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
