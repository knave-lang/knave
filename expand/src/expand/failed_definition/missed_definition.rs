use crate::core::{BindingKind, Namespace};
use crate::expand::Expander;
use crate::reader::{Form, Symbol};

pub(super) struct MissedDefinition<'e, 'x> {
    expander: &'e Expander<'x>,
}

impl<'e, 'x> MissedDefinition<'e, 'x> {
    pub(super) fn new(expander: &'e Expander<'x>) -> Self {
        Self { expander }
    }

    pub(super) fn may_be_behind(&self, expanded: &Form) -> bool {
        self.comes_from_a_macro_of_the_program(expanded)
            || (expanded.as_list().and_then(<[Form]>::first)).is_some_and(|head| {
                !(head.as_symbol()).is_some_and(|head| self.is_known_to_define_nothing(head))
            })
    }

    fn comes_from_a_macro_of_the_program(&self, expanded: &Form) -> bool {
        (self.expander.macro_origin_at(expanded.span()))
            .is_some_and(|origin| !origin.only_through_prelude)
    }

    fn is_known_to_define_nothing(&self, head: &Symbol) -> bool {
        let lookup = self.expander.bindings().lookup(head, Namespace::Value);
        let is_a_macro = |called| matches!(self.expander.kind(called), BindingKind::Macro(_));
        lookup.bound().is_some_and(|called| !is_a_macro(called))
            && (self.expander.tables.globals.failed_macro_use(&lookup)).is_none()
    }
}
