use std::rc::Rc;

use crate::expand::{MacroCallLookup, MacroOrigin};
use crate::source::{SourceId, Span};

pub(in crate::types) struct MacroCallSites {
    name: &'static str,
    call_sites: Vec<Span>,
}

impl MacroCallSites {
    pub(in crate::types) fn new(name: &'static str, call_sites: Vec<Span>) -> Self {
        Self { name, call_sites }
    }

    pub(in crate::types) fn span(start: usize) -> Span {
        Span::new(SourceId::new(0), start..start + 1)
    }

    fn origin(&self, call_site: Span) -> MacroOrigin {
        MacroOrigin {
            name: Rc::from(self.name),
            defined: Self::span(0),
            call_site,
            through_prelude: false,
            only_through_prelude: false,
            in_project: true,
        }
    }
}

impl MacroCallLookup for MacroCallSites {
    fn introducing_macro(&self, span: Span) -> Option<MacroOrigin> {
        self.call_sites.contains(&span).then(|| self.origin(span))
    }

    fn enclosing(&self, _span: Span) -> Option<MacroOrigin> {
        None
    }
}
