use crate::source::Span;

#[derive(Clone, Copy)]
pub struct CallSites {
    user_definition: Option<Span>,
    reached_from: Span,
}

impl CallSites {
    pub fn in_user_module(definition: Span, reached_from: Span) -> Self {
        Self {
            user_definition: Some(definition),
            reached_from,
        }
    }

    pub fn in_prelude(reached_from: Span) -> Self {
        Self {
            user_definition: None,
            reached_from,
        }
    }

    pub fn user_call(&self, span: Span) -> Option<Span> {
        (self.user_definition)
            .filter(|definition| definition.source() == span.source())
            .map(|_| span)
    }

    pub fn reported(&self, span: Span) -> Span {
        self.user_call(span)
            .filter(|written| !self.is_generated(*written))
            .unwrap_or(self.reached_from)
    }

    fn is_generated(&self, written: Span) -> bool {
        self.user_definition == Some(written)
    }
}

#[cfg(test)]
mod tests {
    use super::CallSites;
    use crate::source::{SourceId, Span};

    struct SiteFixture;

    impl SiteFixture {
        fn span(source: usize, start: usize) -> Span {
            Span::new(SourceId::new(source), start..start + 1)
        }
    }

    #[test]
    fn a_user_module_reports_its_own_spans_alone() {
        let call = SiteFixture::span(0, 9);
        let sites = CallSites::in_user_module(SiteFixture::span(0, 0), call);
        let own = SiteFixture::span(0, 5);
        assert_eq!(sites.user_call(own), Some(own));
        assert_eq!(sites.reported(own), own);
        let foreign = SiteFixture::span(1, 5);
        assert_eq!(sites.user_call(foreign), None);
        assert_eq!(sites.reported(foreign), call);
    }

    #[test]
    fn code_that_a_definition_generates_reports_the_call_that_reached_it() {
        let definition = SiteFixture::span(0, 0);
        let call = SiteFixture::span(0, 9);
        let sites = CallSites::in_user_module(definition, call);
        assert_eq!(sites.user_call(definition), Some(definition));
        assert_eq!(sites.reported(definition), call);
    }

    #[test]
    fn a_prelude_module_reports_the_user_call_that_reached_it() {
        let call = SiteFixture::span(0, 3);
        let sites = CallSites::in_prelude(call);
        assert_eq!(sites.user_call(SiteFixture::span(1, 0)), None);
        assert_eq!(sites.reported(SiteFixture::span(1, 0)), call);
    }
}
