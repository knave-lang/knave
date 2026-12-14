use std::mem;

use super::Expansion;
use crate::requests::{ExpansionContext, ScopeChange};
use crate::state::reports::TypeNoteScope;

impl<'s> ScopeChange<Expansion<'s>> for ExpansionContext {
    fn within<T>(
        self,
        expansion: &mut Expansion<'s>,
        body: impl FnOnce(&mut Expansion<'s>) -> T,
    ) -> T {
        let outer = mem::replace(&mut expansion.context, self);
        let result = body(expansion);
        expansion.context = outer;
        result
    }
}

impl<'s> ScopeChange<Expansion<'s>> for TypeNoteScope {
    fn within<T>(
        self,
        expansion: &mut Expansion<'s>,
        body: impl FnOnce(&mut Expansion<'s>) -> T,
    ) -> T {
        let outer = mem::replace(&mut expansion.reports.type_note, self.shown);
        let result = body(expansion);
        expansion.reports.type_note = outer;
        result
    }
}
