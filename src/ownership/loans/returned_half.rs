use super::type_parts::TypeParts;
use crate::ownership::call_ties::{CallTies, CalledSignature};
use crate::types::{PassedCall, Type, TypedExpr, TypedExprKind, TypedLambda, TypedStructExpr};

pub struct ReturnedHalf<'t> {
    ties: &'t dyn CallTies,
}

impl<'t> ReturnedHalf<'t> {
    pub fn new(ties: &'t dyn CallTies) -> Self {
        Self { ties }
    }

    pub fn may_reach_rustc_from(&self, lambda: &TypedLambda) -> bool {
        match lambda.body.tail().map(|tail| &tail.ty) {
            Some(Type::Ref(_, inner)) => {
                inner.is_reference()
                    || (lambda.body.expressions())
                        .any(|expr| self.is_read_from_a_built_value_in(expr))
            }
            _ => false,
        }
    }

    fn is_read_from_a_built_value_in(&self, expr: &TypedExpr) -> bool {
        self.is_read_from_a_built_value(expr)
            || (expr.children().into_iter()).any(|child| self.is_read_from_a_built_value_in(child))
    }

    fn is_read_from_a_built_value(&self, expr: &TypedExpr) -> bool {
        matches!(
            &expr.kind,
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _))
                if TypeParts::exist_in(&owner.ty) && self.borrows_in_place(owner)
        )
    }

    fn borrows_in_place(&self, built: &TypedExpr) -> bool {
        matches!(built.kind, TypedExprKind::Borrow(..))
            || (!self.is_kept_apart_by_a_function(built)
                && (built.children().into_iter()).any(|child| self.borrows_in_place(child)))
    }

    fn is_kept_apart_by_a_function(&self, built: &TypedExpr) -> bool {
        PassedCall::of(built).is_some_and(|call| {
            matches!(
                self.ties.signature_of(call.callee),
                Some(CalledSignature::Emitted(_))
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::ReturnedHalf;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::result_ties::ResultTies;

    struct HalfFixture;

    impl HalfFixture {
        fn may_reach_rustc(body: &str) -> bool {
            let source = LambdaSource::new(&format!(
                "(defn main ()\n  (local lend (fn ((name (ref string))) {body}))\n  (println 1))"
            ));
            ReturnedHalf::new(&ResultTies::new(source.program()))
                .may_reach_rustc_from(source.lambda("lend"))
        }
    }

    #[test]
    fn a_half_that_a_branch_reads_from_a_built_pair_may_reach_rustc() {
        assert!(HalfFixture::may_reach_rustc("(first (pair name (ref 1)))"));
        assert!(HalfFixture::may_reach_rustc(
            "(if true (first (pair name (ref 1))) name)"
        ));
        assert!(!HalfFixture::may_reach_rustc("(if true name name)"));
    }
}
