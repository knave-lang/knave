use super::{Scope, ScopeKind, ScopeSet};
use crate::reader::{Form, Symbol};

pub(crate) struct IntroductionScopes<'s> {
    kinds_in_order_made: &'s [ScopeKind],
}

impl<'s> IntroductionScopes<'s> {
    pub(super) fn over(kinds_in_order_made: &'s [ScopeKind]) -> Self {
        Self {
            kinds_in_order_made,
        }
    }

    pub(crate) fn carried_by(&self, symbol: &Symbol) -> bool {
        symbol
            .scopes()
            .iter_outside_chains()
            .any(|scope| self.is_introduction(scope))
    }

    pub(crate) fn carried_by_binder(&self, binder: &Form) -> bool {
        binder
            .as_symbol()
            .is_some_and(|symbol| self.carried_by(symbol))
    }

    pub(crate) fn on(&self, symbol: &Symbol) -> impl Iterator<Item = Scope> {
        let scopes = symbol.scopes().iter();
        scopes.filter(|scope| self.is_introduction(*scope))
    }

    pub(crate) fn latest_at_head(&self, form: &Form) -> Option<Scope> {
        let head = form.as_list()?.first()?.as_symbol()?;
        head.scopes()
            .largest_matching(|scope| self.is_introduction(scope))
    }

    pub(crate) fn equal_without_introductions(
        &self,
        written: &ScopeSet,
        stored: &ScopeSet,
    ) -> bool {
        stored.is_subset_of(written)
            && !written.any(|scope| !self.is_introduction(scope) && !stored.contains(scope))
    }

    pub(crate) fn remove_from(&self, scopes: &mut ScopeSet) {
        scopes.retain(|scope| !self.is_introduction(scope));
    }

    fn is_introduction(&self, scope: Scope) -> bool {
        self.kinds_in_order_made
            .get(scope.position())
            .is_some_and(|kind| kind.is_introduction())
    }
}

#[cfg(test)]
mod tests {
    use crate::reader::Symbol;
    use crate::scope::{ScopeChain, ScopeKind, ScopeSet, Scopes};

    struct ChainedLocals;

    impl ChainedLocals {
        const COUNT: usize = ScopeSet::SHORTEST_SHARED_PREFIX;

        fn symbol(scopes: &mut Scopes) -> Symbol {
            let chain = ScopeChain::default();
            (0..Self::COUNT).for_each(|_| chain.push(scopes.fresh_local()));
            let mut set = ScopeSet::default();
            set.add_prefix(&chain.prefix().expect("the chain holds scopes"));
            Symbol::with_scopes("name", set)
        }

        fn numbered_as_introductions() -> Scopes {
            let mut scopes = Scopes::default();
            (0..Self::COUNT).for_each(|_| {
                scopes.fresh(ScopeKind::Introduction);
            });
            scopes
        }
    }

    #[test]
    fn the_kind_of_a_chained_local_is_never_looked_up() {
        let symbol = ChainedLocals::symbol(&mut Scopes::default());
        let every_lookup_finds_an_introduction = ChainedLocals::numbered_as_introductions();
        let introductions = every_lookup_finds_an_introduction.introductions();
        assert!(!introductions.carried_by(&symbol));
    }

    #[test]
    fn an_introduction_beside_chained_locals_is_carried() {
        let mut scopes = Scopes::default();
        let mut symbol = ChainedLocals::symbol(&mut scopes);
        let introduction = scopes.fresh(ScopeKind::Introduction);
        symbol.scopes_mut().add(introduction);
        assert!(scopes.introductions().carried_by(&symbol));
    }
}
