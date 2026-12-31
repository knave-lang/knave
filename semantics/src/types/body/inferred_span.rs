use crate::source::Span;

#[derive(Clone, Copy, Default)]
pub(in crate::types) struct InferredSpan {
    innermost: Option<Span>,
}

pub(in crate::types) trait InferredSpanHolder {
    fn inferred_span_mut(&mut self) -> &mut InferredSpan;
}

impl InferredSpan {
    pub(in crate::types) fn around<C: InferredSpanHolder, T>(
        context: &mut C,
        span: Span,
        infer: impl FnOnce(&mut C) -> T,
    ) -> T {
        let inner = Self {
            innermost: Some(span),
        };
        let enclosing = std::mem::replace(context.inferred_span_mut(), inner);
        let inferred = infer(context);
        *context.inferred_span_mut() = enclosing;
        inferred
    }

    pub(in crate::types) fn innermost(self) -> Option<Span> {
        self.innermost
    }
}

#[cfg(test)]
mod tests {
    use super::{InferredSpan, InferredSpanHolder};
    use crate::source::{SourceId, Span};

    #[derive(Default)]
    struct NestedFixture {
        inferring: InferredSpan,
    }

    impl NestedFixture {
        fn outer() -> Span {
            Span::new(SourceId::new(0), 0..9)
        }

        fn inner() -> Span {
            Span::new(SourceId::new(0), 3..5)
        }

        fn innermost(&mut self) -> Option<Span> {
            self.inferring.innermost()
        }

        fn innermost_inside_inner(&mut self) -> Option<Span> {
            InferredSpan::around(self, Self::outer(), |outer| {
                InferredSpan::around(outer, Self::inner(), Self::innermost)
            })
        }

        fn innermost_after_inner(&mut self) -> Option<Span> {
            InferredSpan::around(self, Self::outer(), |outer| {
                InferredSpan::around(outer, Self::inner(), |_| ());
                outer.innermost()
            })
        }
    }

    impl InferredSpanHolder for NestedFixture {
        fn inferred_span_mut(&mut self) -> &mut InferredSpan {
            &mut self.inferring
        }
    }

    #[test]
    fn the_innermost_span_is_the_one_inferred_now() {
        let innermost = NestedFixture::default().innermost_inside_inner();
        assert_eq!(innermost, Some(NestedFixture::inner()));
    }

    #[test]
    fn a_finished_span_gives_way_to_its_enclosing_span() {
        let innermost = NestedFixture::default().innermost_after_inner();
        assert_eq!(innermost, Some(NestedFixture::outer()));
    }
}
