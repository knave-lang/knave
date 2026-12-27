use std::iter;

use super::{Scope, ScopeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EntryAnchor {
    Plain(Option<Scope>),
    Sharing,
}

impl EntryAnchor {
    const UNSCOPED_WORD: u32 = 0;
    const SHARING_WORD: u32 = u32::MAX;

    pub(super) fn seen_from_plain(scopes: &ScopeSet) -> impl Iterator<Item = Self> + '_ {
        Self::plain_anchors_of(scopes)
            .map(Self::Plain)
            .chain(iter::once(Self::Sharing))
    }

    pub(super) fn plain_anchors_of(scopes: &ScopeSet) -> impl Iterator<Item = Option<Scope>> + '_ {
        debug_assert!(scopes.is_plain());
        iter::once(None).chain(scopes.iter_outside_chains().map(Some))
    }

    pub(super) fn word(self) -> u32 {
        match self {
            Self::Plain(None) => Self::UNSCOPED_WORD,
            Self::Plain(Some(scope)) => Self::scope_word(scope),
            Self::Sharing => Self::SHARING_WORD,
        }
    }

    fn scope_word(scope: Scope) -> u32 {
        let word = u32::try_from(scope.position() + 1).expect("a prelude scope number fits a word");
        assert!(
            word < Self::SHARING_WORD,
            "a prelude scope stays below the sharing word"
        );
        word
    }
}

#[cfg(test)]
mod tests {
    use super::EntryAnchor;
    use crate::scope::{ScopeKind, ScopeSet, Scopes};

    #[test]
    fn the_words_follow_the_order_of_the_saved_groups() {
        let mut scopes = Scopes::default();
        let (first, second) = (
            scopes.fresh(ScopeKind::Local),
            scopes.fresh(ScopeKind::Local),
        );
        let words: Vec<u32> = [
            EntryAnchor::Plain(None),
            EntryAnchor::Plain(Some(first)),
            EntryAnchor::Plain(Some(second)),
            EntryAnchor::Sharing,
        ]
        .map(EntryAnchor::word)
        .to_vec();
        assert!(words.is_sorted_by(|left, right| left < right));
    }

    #[test]
    fn a_plain_lookup_sees_the_unscoped_group_each_of_its_scopes_and_the_sharing_group() {
        let mut scopes = Scopes::default();
        let scope = scopes.fresh(ScopeKind::Local);
        let seen: Vec<EntryAnchor> =
            EntryAnchor::seen_from_plain(&ScopeSet::of(&[scope])).collect();
        assert_eq!(
            seen,
            [
                EntryAnchor::Plain(None),
                EntryAnchor::Plain(Some(scope)),
                EntryAnchor::Sharing
            ]
        );
    }
}
