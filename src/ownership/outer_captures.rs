use rustc_hash::FxHashSet;

use super::loans::OuterUses;
use crate::core::{BindingId, ReferenceKind};
use crate::types::{CopyRules, Type, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf};

pub struct OuterCaptures<'a> {
    owned: &'a FxHashSet<BindingId>,
    copy: &'a CopyRules<'a>,
    outer_uses: &'a OuterUses,
}

impl<'a> OuterCaptures<'a> {
    pub fn new(
        owned: &'a FxHashSet<BindingId>,
        copy: &'a CopyRules<'a>,
        outer_uses: &'a OuterUses,
    ) -> Self {
        Self {
            owned,
            copy,
            outer_uses,
        }
    }

    pub fn outer_uses(&self) -> &'a OuterUses {
        self.outer_uses
    }

    pub fn may_be_copied_by(&self, closure: &TypedLambda) -> bool {
        !self.changes_any(closure) && self.all_copy(closure)
    }

    pub fn copied_by(&self, closure: &TypedLambda) -> Vec<BindingId> {
        self.outer_reads(closure)
            .into_iter()
            .map(|(binding, _)| binding)
            .collect()
    }

    fn changes_any(&self, closure: &TypedLambda) -> bool {
        self.outer_uses.of(closure).iter().any(|captured| {
            captured.kind == ReferenceKind::Mutable && self.is_outer(captured.place.root())
        })
    }

    fn all_copy(&self, closure: &TypedLambda) -> bool {
        self.outer_reads(closure)
            .into_iter()
            .all(|(_, ty)| self.copy.is_copy(ty))
    }

    fn outer_reads<'l>(&self, closure: &'l TypedLambda) -> Vec<(BindingId, &'l Type)> {
        let mut reads = Vec::new();
        for expr in closure.body.expressions() {
            self.collect_outer_reads(expr, &mut reads);
        }
        reads
    }

    fn collect_outer_reads<'l>(&self, expr: &'l TypedExpr, reads: &mut Vec<(BindingId, &'l Type)>) {
        match expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) if self.is_outer(binding) => {
                reads.push((binding, &expr.ty));
            }
            _ => {
                for child in expr.children() {
                    self.collect_outer_reads(child, reads);
                }
            }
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
    use crate::ownership::loans::OuterUses;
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
            OuterCaptures::new(&owned, &copy, &OuterUses::default())
                .may_be_copied_by(Self::returned_closure(lambda))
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
