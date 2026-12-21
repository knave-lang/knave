use rustc_hash::FxHashSet;

use super::loans::CaptureUses;
use crate::core::{BindingId, ReferenceKind};
use crate::types::{CopyRules, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf};

pub struct OuterCaptures<'a> {
    owned: &'a FxHashSet<BindingId>,
    copy: &'a CopyRules<'a>,
}

impl<'a> OuterCaptures<'a> {
    pub fn new(owned: &'a FxHashSet<BindingId>, copy: &'a CopyRules<'a>) -> Self {
        Self { owned, copy }
    }

    pub fn may_be_copied_by(&self, closure: &TypedLambda) -> bool {
        !self.changes_any(closure) && self.all_copy(closure)
    }

    pub fn copied_by(&self, closure: &TypedLambda) -> Vec<BindingId> {
        let mut copied = Vec::new();
        for expr in closure.body.expressions() {
            self.collect_outer_reads(expr, &mut copied);
        }
        copied
    }

    fn collect_outer_reads(&self, expr: &TypedExpr, copied: &mut Vec<BindingId>) {
        match expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) if self.is_outer(binding) => {
                copied.push(binding);
            }
            _ => {
                for child in expr.children() {
                    self.collect_outer_reads(child, copied);
                }
            }
        }
    }

    fn changes_any(&self, closure: &TypedLambda) -> bool {
        CaptureUses::in_body_of(closure)
            .into_iter()
            .any(|captured| {
                captured.kind == ReferenceKind::Mutable && self.is_outer(captured.place.root())
            })
    }

    fn all_copy(&self, closure: &TypedLambda) -> bool {
        closure
            .body
            .expressions()
            .all(|expr| self.reads_only_copy_values(expr))
    }

    fn reads_only_copy_values(&self, expr: &TypedExpr) -> bool {
        match expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) if self.is_outer(binding) => {
                self.copy.is_copy(&expr.ty)
            }
            _ => expr
                .children()
                .into_iter()
                .all(|child| self.reads_only_copy_values(child)),
        }
    }

    fn is_outer(&self, binding: BindingId) -> bool {
        !self.owned.contains(&binding)
    }
}

#[cfg(test)]
mod tests {
    use super::OuterCaptures;
    use crate::ownership::definitions::LocalDefinitions;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::types::{CopyRules, TypedExprKind, TypedLambda};

    struct CaptureFixture {
        source: LambdaSource,
    }

    impl CaptureFixture {
        const RETURNING_LAMBDAS: &str = "
            (defn main ()
              (local bonus 100)
              (local count 0)
              (local name (str \"Ada\"))
              (local adder (fn (x) (fn (y) (+ x y bonus))))
              (local counter (fn () (fn () (set! count (+ count 1)) count)))
              (local greeter (fn (greeting) (fn () (str greeting name))))
              (println ((adder 1) 2) ((counter)) ((greeter (str \"hi \")))))";

        fn new() -> Self {
            Self {
                source: LambdaSource::new(Self::RETURNING_LAMBDAS),
            }
        }

        fn may_copy_returned_closure_of(&self, returning: &str) -> bool {
            let lambda = self.source.lambda(returning);
            let owned = LocalDefinitions::default().of(lambda);
            let program = self.source.program();
            let copy = CopyRules::new(&program.declarations, &program.generics);
            OuterCaptures::new(&owned, &copy).may_be_copied_by(Self::returned_closure(lambda))
        }

        fn returned_closure(lambda: &TypedLambda) -> &TypedLambda {
            match &lambda.body.tail().expect("the lambda returns a value").kind {
                TypedExprKind::Fn(closure) => closure,
                _ => panic!("the lambda returns a closure"),
            }
        }
    }

    #[test]
    fn a_closure_that_reads_an_outer_copy_value_may_copy_it() {
        assert!(CaptureFixture::new().may_copy_returned_closure_of("adder"));
    }

    #[test]
    fn a_closure_that_changes_an_outer_copy_value_keeps_borrowing_it() {
        assert!(!CaptureFixture::new().may_copy_returned_closure_of("counter"));
    }

    #[test]
    fn a_closure_that_reads_an_outer_string_keeps_borrowing_it() {
        assert!(!CaptureFixture::new().may_copy_returned_closure_of("greeter"));
    }
}
