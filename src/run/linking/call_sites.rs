use crate::source::{SourceId, Span};

#[derive(Clone, Copy)]
pub struct CallSites {
    user_source: Option<SourceId>,
    reached_from: Span,
}

impl CallSites {
    pub fn in_user_module(definition: Span) -> Self {
        Self {
            user_source: Some(definition.source()),
            reached_from: definition,
        }
    }

    pub fn in_prelude(reached_from: Span) -> Self {
        Self {
            user_source: None,
            reached_from,
        }
    }

    pub fn user_call(&self, span: Span) -> Option<Span> {
        (self.user_source == Some(span.source())).then_some(span)
    }

    pub fn reported(&self, span: Span) -> Span {
        self.user_call(span).unwrap_or(self.reached_from)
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
        let definition = SiteFixture::span(0, 0);
        let sites = CallSites::in_user_module(definition);
        let own = SiteFixture::span(0, 5);
        assert_eq!(sites.user_call(own), Some(own));
        assert_eq!(sites.reported(own), own);
        let foreign = SiteFixture::span(1, 5);
        assert_eq!(sites.user_call(foreign), None);
        assert_eq!(sites.reported(foreign), definition);
    }

    #[test]
    fn a_prelude_module_reports_the_user_call_that_reached_it() {
        let call = SiteFixture::span(0, 3);
        let sites = CallSites::in_prelude(call);
        assert_eq!(sites.user_call(SiteFixture::span(1, 0)), None);
        assert_eq!(sites.reported(SiteFixture::span(1, 0)), call);
    }
}
