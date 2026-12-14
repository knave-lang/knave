use std::rc::Rc;

use crate::expand::MacroCallLookup;
use crate::source::Span;

pub(super) struct MacroOrigins {
    lookup: Rc<dyn MacroCallLookup>,
}

impl MacroOrigins {
    pub(super) fn new(lookup: Rc<dyn MacroCallLookup>) -> Self {
        Self { lookup }
    }

    pub(super) fn macro_name(&self, span: Span) -> Option<Rc<str>> {
        Some(self.lookup.introducing_macro(span)?.name)
    }
}

impl Default for MacroOrigins {
    fn default() -> Self {
        Self::new(<dyn MacroCallLookup>::empty())
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::MacroOrigins;
    use crate::expand::{MacroCallLookup, MacroOrigin};
    use crate::source::{SourceId, Span};

    struct OneMacroCall {
        origin: MacroOrigin,
    }

    impl MacroCallLookup for OneMacroCall {
        fn introducing_macro(&self, span: Span) -> Option<MacroOrigin> {
            (span == self.origin.call_site).then(|| self.origin.clone())
        }

        fn enclosing(&self, _span: Span) -> Option<MacroOrigin> {
            None
        }
    }

    struct MacroNameFixture {
        origins: MacroOrigins,
    }

    impl MacroNameFixture {
        const MACRO: &str = "unless";

        fn new() -> Self {
            let origin = MacroOrigin {
                name: Rc::from(Self::MACRO),
                defined: Self::span(0),
                call_site: Self::call_site(),
                through_prelude: false,
                in_project: true,
            };
            let origins = MacroOrigins::new(Rc::new(OneMacroCall { origin }));
            Self { origins }
        }

        fn call_site() -> Span {
            Self::span(10)
        }

        fn span(start: usize) -> Span {
            Span::new(SourceId::new(0), start..start + 1)
        }
    }

    #[test]
    fn a_span_a_macro_introduced_is_named_by_that_macro() {
        let fixture = MacroNameFixture::new();
        let name = fixture.origins.macro_name(MacroNameFixture::call_site());
        assert_eq!(name.as_deref(), Some(MacroNameFixture::MACRO));
    }

    #[test]
    fn a_span_no_macro_introduced_has_no_macro_name() {
        let fixture = MacroNameFixture::new();
        assert!(
            fixture
                .origins
                .macro_name(MacroNameFixture::span(20))
                .is_none()
        );
    }
}
