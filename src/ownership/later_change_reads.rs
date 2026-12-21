use super::loans::CaptureUses;
use crate::core::{BindingId, ReferenceKind};
use crate::source::Span;
use crate::types::{TypedExpr, TypedExprKind, TypedLambda, TypedLeaf};

pub struct LaterChangeReads<'a> {
    returning: &'a TypedLambda,
}

impl<'a> LaterChangeReads<'a> {
    pub fn of(returning: &'a TypedLambda) -> Self {
        Self { returning }
    }

    pub fn reads_a_change_of(&self, closure: &TypedExpr) -> bool {
        let Some(lambda) = closure.lambda_value() else {
            return false;
        };
        CaptureUses::in_body_of(lambda)
            .into_iter()
            .filter(|captured| captured.kind == ReferenceKind::Mutable)
            .any(|captured| self.uses_after(captured.place.root(), closure.span))
    }

    fn uses_after(&self, binding: BindingId, made: Span) -> bool {
        self.returning
            .body
            .expressions()
            .any(|expr| Self::used_in_after(expr, binding, made))
    }

    fn used_in_after(expr: &TypedExpr, binding: BindingId, made: Span) -> bool {
        match expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(used)) if used == binding => {
                Self::follows(expr.span, made)
            }
            _ => expr
                .children()
                .into_iter()
                .any(|child| Self::used_in_after(child, binding, made)),
        }
    }

    fn follows(span: Span, made: Span) -> bool {
        span.source() == made.source() && span.range().start >= made.range().end
    }
}

#[cfg(test)]
mod tests {
    use super::LaterChangeReads;
    use crate::ownership::lambda_source::LambdaSource;

    struct ReadFixture {
        source: LambdaSource,
    }

    impl ReadFixture {
        const COUNTERS: &str = "
            (defn main ()
              (local read-after
                (fn ()
                  (local count 0)
                  (local bump (fn () (set! count (+ count 1)) count))
                  (bump)
                  (println count)
                  bump))
              (local read-before
                (fn ()
                  (local total 0)
                  (println total)
                  (local add (fn () (set! total (+ total 1)) total))
                  add))
              (local shown-after
                (fn ()
                  (local seen 0)
                  (local show (fn () seen))
                  (println seen)
                  show))
              (println ((read-after)) ((read-before)) ((shown-after))))";

        fn new() -> Self {
            Self {
                source: LambdaSource::new(Self::COUNTERS),
            }
        }

        fn reads_a_change(&self, returning: &str, closure: &str) -> bool {
            LaterChangeReads::of(self.source.lambda(returning))
                .reads_a_change_of(self.source.bound(closure))
        }
    }

    #[test]
    fn a_read_after_the_closure_that_changes_the_local_is_a_later_read() {
        assert!(ReadFixture::new().reads_a_change("read-after", "bump"));
    }

    #[test]
    fn a_read_before_the_closure_is_made_is_no_later_read() {
        assert!(!ReadFixture::new().reads_a_change("read-before", "add"));
    }

    #[test]
    fn a_later_read_of_a_local_the_closure_only_reads_is_no_change() {
        assert!(!ReadFixture::new().reads_a_change("shown-after", "show"));
    }
}
