use rustc_hash::FxHashSet;

use crate::core::{BindingId, ClosureKind};
use crate::types::{
    Type, TypedBinder, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLambda,
};

#[derive(Default)]
pub struct ChangingClosures {
    bound: FxHashSet<BindingId>,
}

impl ChangingClosures {
    pub fn of(definition: &TypedExpr) -> Self {
        let mut found = Self::default();
        found.expr(definition);
        found
    }

    pub fn may_be(&self, local: BindingId) -> bool {
        self.bound.contains(&local)
    }

    fn expr(&mut self, expr: &TypedExpr) {
        match &expr.kind {
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                for binder in matched.arms.iter().flat_map(|arm| arm.pattern.binders()) {
                    self.bind(binder, &matched.value);
                }
            }
            TypedExprKind::Call(callee, arguments)
                if let Some(lambda) = TypedLambda::inlinable_literal(callee) =>
            {
                for (parameter, argument) in lambda.params.iter().zip(arguments) {
                    self.bind(parameter, &argument.value);
                }
                self.locals(lambda.body.items.iter());
            }
            TypedExprKind::Fn(lambda) => self.locals(lambda.body.items.iter()),
            TypedExprKind::Control(TypedControl::Block(block)) => self.locals(block.items.iter()),
            _ => {}
        }
        (expr.children().into_iter()).for_each(|child| self.expr(child));
    }

    fn locals<'e>(&mut self, items: impl Iterator<Item = &'e TypedBodyItem>) {
        for (binder, value) in items.filter_map(TypedBodyItem::as_let) {
            self.bind(binder, value);
        }
    }

    fn bind(&mut self, binder: &TypedBinder, value: &TypedExpr) {
        let changes_nothing = matches!(&value.kind, TypedExprKind::Fn(lambda)
            if lambda.kind == ClosureKind::Fn);
        if matches!(binder.ty, Type::Function(..)) && !changes_nothing {
            self.bound.insert(binder.binding);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ChangingClosures;
    use crate::ownership::OwnershipChecker;
    use crate::types::owners::MentionedLocals;
    use crate::types::{TypedExpr, TypedProgramFixture};

    struct ClosureFixture {
        typed: TypedProgramFixture,
    }

    impl ClosureFixture {
        fn may_change(body: &str) -> bool {
            let mut typed = TypedProgramFixture::new(&format!(
                "(type made (fn () (fn (int) int)))
                 (defn made () (fn (n) n))
                 (type run (fn ((fn (int) int)) int))
                 (defn run (watched) (watched 1))
                 (defn main () (let (v (vec 1)) {body}) (println (run (fn (n) n)) ((made) 1)))"
            ));
            OwnershipChecker::waived(typed.program_mut());
            let fixture = Self { typed };
            let main = fixture.typed.definition_value("main");
            let run = fixture.typed.definition_value("run");
            [main, run].into_iter().any(|definition| {
                let closures = ChangingClosures::of(definition);
                fixture.is_any_watched(definition, &closures)
            })
        }

        fn is_any_watched(&self, expr: &TypedExpr, closures: &ChangingClosures) -> bool {
            let bindings = &self.typed.program().bindings;
            let is_watched =
                |local| bindings.get(local).name() == "watched" && closures.may_be(local);
            expr.binders()
                .iter()
                .any(|binder| is_watched(binder.binding))
                || (MentionedLocals::of(expr).into_iter()).any(|(local, _)| is_watched(local))
        }
    }

    #[test]
    fn a_closure_that_changes_nothing_and_a_parameter_are_no_changing_closures() {
        for body in [
            "(let (watched (fn (n) (+ n (len v)))) (println (watched 1)))",
            "(println (len v))",
            "((fn (watched) (println (len watched))) v)",
        ] {
            assert!(!ClosureFixture::may_change(body), "{body}");
        }
    }

    #[test]
    fn a_closure_that_may_change_a_captured_value_is_a_changing_closure() {
        for body in [
            "(let (watched (fn (n) (push! v n))) (watched 1))",
            "(let (watched (made)) (println (watched 1)))",
            "((fn (watched) (watched 1)) (fn (n) (push! v n)))",
            "(let-match ((pair watched k) (pair (made) 1)) (println (watched k)))",
            "(let (outer (fn (n) (local watched (made)) (watched n))) (println (outer 1)))",
            "((fn (n) (local watched (made)) (println (watched n))) 1)",
        ] {
            assert!(ClosureFixture::may_change(body), "{body}");
        }
    }
}
