use crate::core::{BindingId, BindingKind, Namespace};
use crate::expand::Expander;
use crate::reader::Symbol;

pub(in crate::expand) struct PatternHeads<'e, 'x> {
    expander: &'e Expander<'x>,
}

impl<'e, 'x> PatternHeads<'e, 'x> {
    pub(in crate::expand) fn new(expander: &'e Expander<'x>) -> Self {
        Self { expander }
    }

    pub(in crate::expand) fn resolve_use(&self, head: &Symbol) -> bool {
        if self.variant(head).is_some() || self.structure(head).is_some() {
            return true;
        }
        let variants = (self.expander.bindings()).resolve_variants_ending_in(head, |_| true);
        !variants.is_empty()
    }

    pub(super) fn variant(&self, head: &Symbol) -> Option<BindingId> {
        let lookup = self.expander.bindings().lookup(head, Namespace::Value);
        lookup.bound_where(|binding| {
            matches!(self.expander.kind(binding), BindingKind::Variant(_, _))
                || self.expander.tables.globals.is_failed_definition(binding)
        })
    }

    pub(super) fn structure(&self, head: &Symbol) -> Option<BindingId> {
        let lookup = self.expander.bindings().lookup(head, Namespace::Type);
        lookup.bound_where(|binding| matches!(self.expander.kind(binding), BindingKind::Struct(_)))
    }
}
