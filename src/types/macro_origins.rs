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

    pub(super) fn is_introduced_by_the_prelude(&self, span: Span) -> bool {
        (self.lookup.introducing_macro(span)).is_some_and(|origin| origin.only_through_prelude)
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
    use crate::source::Span;
    use crate::types::macro_call_sites::MacroCallSites;

    struct MacroNameFixture {
        origins: MacroOrigins,
    }

    impl MacroNameFixture {
        const MACRO: &str = "unless";

        fn new() -> Self {
            let calls = MacroCallSites::new(Self::MACRO, vec![Self::call_site()]);
            let origins = MacroOrigins::new(Rc::new(calls));
            Self { origins }
        }

        fn call_site() -> Span {
            MacroCallSites::span(10)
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
                .macro_name(MacroCallSites::span(20))
                .is_none()
        );
    }
}
