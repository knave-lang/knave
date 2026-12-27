use super::lambda_address::LambdaAddress;
use super::loans::{CaptureUse, CaptureUses};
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

    pub fn reads_a_change_of(&self, closure: &TypedLambda, made: Span) -> bool {
        self.reads_a_capture_of(closure, made, |captured| {
            captured.kind == ReferenceKind::Mutable
        })
    }

    pub fn reads_a_capture_of(
        &self,
        closure: &TypedLambda,
        made: Span,
        is_sought: impl Fn(&CaptureUse) -> bool,
    ) -> bool {
        CaptureUses::in_body_of(closure)
            .into_iter()
            .filter(is_sought)
            .map(|captured| captured.place.root())
            .any(|sought| {
                self.uses_after(sought, made) || self.captured_by_another_closure(sought, closure)
            })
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

    fn captured_by_another_closure(&self, binding: BindingId, closure: &TypedLambda) -> bool {
        let closure = LambdaAddress::of(closure);
        self.returning
            .body
            .expressions()
            .any(|expr| Self::captured_in(expr, binding, closure))
    }

    fn captured_in(expr: &TypedExpr, binding: BindingId, closure: LambdaAddress) -> bool {
        match &expr.kind {
            TypedExprKind::Fn(other) if LambdaAddress::of(other) == closure => false,
            TypedExprKind::Fn(other) => CaptureUses::in_body_of(other)
                .iter()
                .any(|captured| captured.place.root() == binding),
            _ => expr
                .children()
                .into_iter()
                .any(|child| Self::captured_in(child, binding, closure)),
        }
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
              (local shown-by-another
                (fn ()
                  (local tally 0)
                  (local show (fn () tally))
                  (local step (fn () (set! tally (+ tally 1)) tally))
                  (step)
                  (println (show))
                  step))
              (println ((read-after)) ((read-before)) ((shown-after)) ((shown-by-another))))";

        fn new() -> Self {
            Self {
                source: LambdaSource::new(Self::COUNTERS),
            }
        }

        fn reads_a_change(&self, returning: &str, closure: &str) -> bool {
            LaterChangeReads::of(self.source.lambda(returning))
                .reads_a_change_of(self.source.lambda(closure), self.source.bound(closure).span)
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
    fn another_closure_that_captures_the_changed_local_is_a_later_read() {
        assert!(ReadFixture::new().reads_a_change("shown-by-another", "step"));
    }

    #[test]
    fn a_later_read_of_a_local_the_closure_only_reads_is_no_change() {
        assert!(!ReadFixture::new().reads_a_change("shown-after", "show"));
    }
}
