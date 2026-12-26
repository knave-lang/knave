use rustc_hash::FxHashMap;

use super::open_arguments::OpenArguments;
use crate::core::BindingId;
use crate::types::scheme_match::SchemeMatch;
use crate::types::ty::Type;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CopyKey {
    reader: BindingId,
    owners: Vec<Type>,
}

impl CopyKey {
    pub(super) fn new(reader: BindingId, owners: &[Type]) -> Self {
        Self {
            reader,
            owners: OpenArguments::numbered_in(owners),
        }
    }

    pub(super) fn may_hold(owner: &Type) -> bool {
        matches!(owner, Type::Named(..)) && !owner.has_vars()
    }

    pub(super) fn reader(&self) -> BindingId {
        self.reader
    }

    pub(super) fn owners(&self) -> &[Type] {
        &self.owners
    }

    pub(super) fn looser(known: Option<Self>, found: Option<Self>) -> Option<Self> {
        match (known, found) {
            (Some(known), Some(found)) if found.loosens(&known) => Some(found),
            (known, found) => known.or(found),
        }
    }

    fn loosens(&self, known: &Self) -> bool {
        let mut bound = FxHashMap::default();
        let matches_known = (self.owners.iter().zip(&known.owners))
            .all(|(owner, known)| SchemeMatch::bind(owner, known, &mut bound));
        let at_known = self.owners.iter().map(|owner| owner.substitute(&bound));
        self != known
            && self.reader == known.reader
            && matches_known
            && at_known.eq(known.owners.iter().cloned())
    }

    pub(super) fn takes(&self, passed: &Type) -> bool {
        (self.owners.iter()).any(|owner| OpenArguments::are_alike(owner, passed))
    }

    pub(super) fn declaration_order(&self) -> (BindingId, Vec<BindingId>, String) {
        let named = self.owners.iter().flat_map(Self::named).collect();
        (self.reader, named, format!("{:?}", self.owners))
    }

    fn named(owner: &Type) -> Vec<BindingId> {
        let head = match owner {
            Type::Named(binding, _) => Some(*binding),
            _ => None,
        };
        let parts = owner.parts().into_iter().flat_map(Self::named);
        head.into_iter().chain(parts).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::CopyKey;
    use crate::core::BindingId;
    use crate::types::{GenericId, Type, TypeVar};

    struct Keys;

    impl Keys {
        const READER: BindingId = BindingId::from_index(0);
        const OTHER_READER: BindingId = BindingId::from_index(1);
        const DUO: BindingId = BindingId::from_index(2);

        fn duo(first: Type, second: Type) -> CopyKey {
            CopyKey::new(Self::READER, &[Type::Named(Self::DUO, vec![first, second])])
        }

        fn open(index: usize) -> Type {
            Type::Generic(GenericId::new(index))
        }
    }

    #[test]
    fn a_key_with_an_open_argument_loosens_a_key_with_a_known_one() {
        let open = Keys::duo(Keys::open(0), Type::bool());
        let known = Keys::duo(Type::unit(), Type::bool());
        assert!(open.loosens(&known));
        assert!(!known.loosens(&open));
    }

    #[test]
    fn a_key_does_not_loosen_itself() {
        let open = Keys::duo(Keys::open(0), Keys::open(1));
        assert!(!open.loosens(&Keys::duo(Keys::open(5), Keys::open(4))));
    }

    #[test]
    fn a_key_that_ties_its_arguments_does_not_loosen_one_that_differs_in_them() {
        let tied = Keys::duo(Keys::open(0), Keys::open(0));
        assert!(!tied.loosens(&Keys::duo(Type::unit(), Type::bool())));
        assert!(tied.loosens(&Keys::duo(Type::bool(), Type::bool())));
    }

    #[test]
    fn a_key_does_not_loosen_the_key_of_another_reader() {
        let owner = |argument| Type::Named(Keys::DUO, vec![argument]);
        let open = CopyKey::new(Keys::READER, &[owner(Keys::open(0))]);
        let known = CopyKey::new(Keys::OTHER_READER, &[owner(Type::bool())]);
        assert!(!open.loosens(&known));
    }

    #[test]
    fn a_key_takes_a_struct_like_its_own_owner() {
        let tied = Keys::duo(Keys::open(0), Keys::open(0));
        let duo = |first, second| Type::Named(Keys::DUO, vec![first, second]);
        assert!(tied.takes(&duo(Keys::open(4), Keys::open(4))));
        assert!(!tied.takes(&duo(Keys::open(4), Keys::open(5))));
    }

    #[test]
    fn a_key_holds_a_struct_whose_arguments_are_settled() {
        let owner = |argument| Type::Named(Keys::DUO, vec![argument]);
        assert!(CopyKey::may_hold(&owner(Keys::open(0))));
        assert!(!CopyKey::may_hold(&owner(Type::Var(TypeVar::new(0)))));
        assert!(!CopyKey::may_hold(&Type::bool()));
    }
}
