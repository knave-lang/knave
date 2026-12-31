use std::cell::OnceCell;

use super::macro_runtime::MacroRuntime;
use super::saved_values::SavedCompileTimeValues;
use crate::core::BindingId;
use crate::interpret::{BooleanSymbols, Closure, Value};
use crate::scope::ScopeSet;

pub(super) struct MacroCode<'r> {
    runtime: &'r dyn MacroRuntime,
    saved: SavedCompileTimeValues,
    prelude_booleans: OnceCell<BooleanSymbols>,
    bare_booleans: BooleanSymbols,
}

impl<'r> MacroCode<'r> {
    pub(super) fn new(runtime: &'r dyn MacroRuntime) -> Self {
        Self {
            runtime,
            saved: SavedCompileTimeValues::default(),
            prelude_booleans: OnceCell::new(),
            bare_booleans: BooleanSymbols::new(&ScopeSet::default()),
        }
    }

    pub(super) fn adopt(&mut self, saved: SavedCompileTimeValues) {
        self.saved = saved;
    }

    pub(super) fn runtime(&self) -> &'r dyn MacroRuntime {
        self.runtime
    }

    pub(super) fn saved_closure(&self, binding: BindingId) -> Option<Closure> {
        self.saved.macro_closure(binding)
    }

    pub(super) fn saved_global(&self, binding: BindingId) -> Option<Value> {
        self.saved.global(binding)
    }

    pub(super) fn boolean_symbols(
        &self,
        prelude_scopes: impl FnOnce() -> Option<ScopeSet>,
    ) -> &BooleanSymbols {
        if let Some(symbols) = self.prelude_booleans.get() {
            return symbols;
        }
        match prelude_scopes() {
            Some(scopes) => (self.prelude_booleans).get_or_init(|| BooleanSymbols::new(&scopes)),
            None => &self.bare_booleans,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::MacroCode;
    use crate::expand::FixtureRuntime;
    use crate::interpret::BooleanSymbols;
    use crate::reader::Form;
    use crate::scope::{ScopeKind, ScopeSet, Scopes};
    use crate::source::{SourceId, Span};

    struct WrittenTrue;

    impl WrittenTrue {
        fn prelude_scopes() -> ScopeSet {
            let mut scopes = ScopeSet::default();
            scopes.add(Scopes::default().fresh(ScopeKind::Module));
            scopes
        }

        fn has_prelude_scopes(symbols: &BooleanSymbols) -> bool {
            let written = symbols.written_true(Span::new(SourceId::new(0), 0..4));
            let symbol = written.as_form().and_then(Form::as_symbol).cloned();
            symbol.is_some_and(|symbol| *symbol.scopes() == Self::prelude_scopes())
        }
    }

    #[test]
    fn a_boolean_takes_the_scopes_of_the_prelude_once_it_is_registered() {
        let runtime = FixtureRuntime;
        let code = MacroCode::new(&runtime);
        assert!(!WrittenTrue::has_prelude_scopes(
            code.boolean_symbols(|| None)
        ));
        let registered = || Some(WrittenTrue::prelude_scopes());
        assert!(WrittenTrue::has_prelude_scopes(
            code.boolean_symbols(registered)
        ));
        assert!(WrittenTrue::has_prelude_scopes(
            code.boolean_symbols(|| None)
        ));
    }
}
