use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{
    TypedArgument, TypedAssignment, TypedBinder, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
    WholeWrite,
};

pub struct LocalUses {
    used: FxHashSet<BindingId>,
    replaced: FxHashSet<BindingId>,
}

impl LocalUses {
    pub fn of(definition: &TypedExpr) -> Self {
        let mut search = UseSearch::default();
        match &definition.kind {
            TypedExprKind::Fn(lambda) => search.body(lambda),
            _ => search.expr(definition),
        }
        Self {
            used: search.used,
            replaced: search.replaced,
        }
    }

    pub fn uses(&self, binding: BindingId) -> bool {
        self.used.contains(&binding)
    }

    pub fn replace(&self, binding: BindingId) -> bool {
        self.replaced.contains(&binding)
    }
}

#[derive(Default)]
struct UseSearch<'e> {
    used: FxHashSet<BindingId>,
    replaced: FxHashSet<BindingId>,
    parameters: &'e [TypedBinder],
    closure_locals: Option<FxHashSet<BindingId>>,
}

impl<'e> UseSearch<'e> {
    fn body(&mut self, lambda: &'e TypedLambda) {
        let outer = std::mem::replace(&mut self.parameters, &lambda.params);
        self.bind(lambda.binders());
        for expr in lambda.body.expressions() {
            self.expr(expr);
        }
        self.parameters = outer;
    }

    fn bind(&mut self, binders: impl IntoIterator<Item = &'e TypedBinder>) {
        if let Some(locals) = &mut self.closure_locals {
            locals.extend(binders.into_iter().map(|binder| binder.binding));
        }
    }

    fn expr(&mut self, expr: &'e TypedExpr) {
        self.bind(expr.binders());
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                self.used.insert(*binding);
            }
            TypedExprKind::Fn(lambda) => self.closure(lambda),
            TypedExprKind::Call(callee, arguments)
                if let Some(lambda) = TypedLambda::inlinable_literal(callee) =>
            {
                self.arguments(arguments);
                self.body(lambda);
            }
            TypedExprKind::Recur(arguments) => self.recurrence(arguments),
            TypedExprKind::Assign(assignment)
                if let Some(local) = WholeWrite::of(assignment).and_then(|write| write.local()) =>
            {
                self.replacement(local, assignment);
            }
            _ => expr
                .children()
                .into_iter()
                .for_each(|child| self.expr(child)),
        }
    }

    fn closure(&mut self, lambda: &'e TypedLambda) {
        let outer = self.closure_locals.replace(FxHashSet::default());
        self.body(lambda);
        self.closure_locals = outer;
    }

    fn arguments(&mut self, arguments: &'e [TypedArgument]) {
        for argument in arguments {
            self.expr(&argument.value);
        }
    }

    fn recurrence(&mut self, arguments: &'e [TypedArgument]) {
        for (position, argument) in arguments.iter().enumerate() {
            let keeps_its_value = (self.parameters.get(position))
                .is_some_and(|parameter| argument.passes_local(parameter.binding));
            if !keeps_its_value {
                self.expr(&argument.value);
            }
        }
    }

    fn replacement(&mut self, local: BindingId, assignment: &'e TypedAssignment) {
        self.replaced.insert(local);
        if self.captures(local) {
            self.used.insert(local);
        }
        self.expr(&assignment.value().value);
    }

    fn captures(&self, local: BindingId) -> bool {
        (self.closure_locals.as_ref()).is_some_and(|locals| !locals.contains(&local))
    }
}

#[cfg(test)]
mod tests {
    use super::LocalUses;
    use crate::core::BindingId;
    use crate::types::{TypedExpr, TypedProgramFixture};

    struct UsesFixture {
        typed: TypedProgramFixture,
    }

    impl UsesFixture {
        fn new(body: &str) -> Self {
            Self {
                typed: TypedProgramFixture::new(&format!("(defn main () {body})")),
            }
        }

        fn uses(body: &str) -> bool {
            let (uses, watched) = Self::new(body).found();
            uses.uses(watched)
        }

        fn replaces(body: &str) -> bool {
            let (uses, watched) = Self::new(body).found();
            uses.replace(watched)
        }

        fn found(&self) -> (LocalUses, BindingId) {
            let definition = self.typed.definition_value("main");
            let watched = (self.binding_named(definition)).expect("the body binds watched");
            (LocalUses::of(definition), watched)
        }

        fn binding_named(&self, expr: &TypedExpr) -> Option<BindingId> {
            let bindings = &self.typed.program().bindings;
            let bound = expr.binders().into_iter().map(|binder| binder.binding);
            bound
                .into_iter()
                .find(|binding| bindings.get(*binding).name() == "watched")
                .or_else(|| {
                    let mut children = expr.children().into_iter();
                    children.find_map(|child| self.binding_named(child))
                })
        }
    }

    #[test]
    fn only_a_whole_replacement_replaces_a_local() {
        for (body, replaces) in [
            ("(let (watched (vec 1)) (set! watched (vec 2)))", true),
            ("(let (watched (vec 1)) (push! watched 2))", false),
            ("(let (watched (vec 1)) (println (len watched)))", false),
        ] {
            assert_eq!(UsesFixture::replaces(body), replaces, "{body}");
        }
    }

    #[test]
    fn an_unmentioned_local_is_unused() {
        assert!(!UsesFixture::uses("(let (watched 1) (println 2))"));
    }

    #[test]
    fn a_read_is_a_use() {
        assert!(UsesFixture::uses("(let (watched 1) (println watched))"));
    }

    #[test]
    fn a_replacement_is_no_use() {
        assert!(!UsesFixture::uses("(let (watched 1) (set! watched 2))"));
    }

    #[test]
    fn a_replacement_that_reads_the_old_value_is_a_use() {
        assert!(UsesFixture::uses(
            "(let (watched 1) (set! watched (+ watched 1)))"
        ));
    }

    #[test]
    fn a_write_through_the_local_is_a_use() {
        assert!(UsesFixture::uses(
            "(let (watched (vec 1)) (push! watched 2))"
        ));
    }

    #[test]
    fn a_replacement_from_a_closure_is_a_use() {
        assert!(UsesFixture::uses(
            "(let (watched 1 change (fn () (set! watched 2))) (change))"
        ));
    }

    #[test]
    fn a_replacement_of_a_local_of_the_same_closure_is_no_use() {
        assert!(!UsesFixture::uses(
            "(let (change (fn () (let (watched 1) (set! watched 2)))) (change))"
        ));
    }

    #[test]
    fn a_replacement_in_an_inner_closure_is_a_use() {
        assert!(UsesFixture::uses(
            "(let (change (fn () (let (watched 1 inner (fn () (set! watched 2))) (inner)))) (change))"
        ));
    }

    #[test]
    fn a_loop_binder_passed_on_unchanged_is_unused() {
        assert!(!UsesFixture::uses(
            "(loop (watched 1 i 0) (if (< i 1) (recur watched (+ i 1)) (println i)))"
        ));
    }

    #[test]
    fn a_loop_binder_passed_to_another_position_is_a_use() {
        assert!(UsesFixture::uses(
            "(loop (watched 1 other 2 i 0) (if (< i 1) (recur other watched (+ i 1)) (println i)))"
        ));
    }

    #[test]
    fn a_recurrence_of_an_inner_loop_uses_the_outer_binder() {
        assert!(UsesFixture::uses(
            "(loop (watched 1) (loop (inner 0 i 0) (if (< i 1) (recur watched (+ i 1)) (println i))))"
        ));
    }

    #[test]
    fn an_argument_of_a_closure_called_in_place_is_a_use() {
        assert!(UsesFixture::uses(
            "(let (watched 1) ((fn (x) (println x)) watched))"
        ));
    }
}
