use rustc_hash::FxHashMap;

use super::copy_key::CopyKey;
use super::copy_site::CopySite;

type TakenCopies = Vec<Option<CopyKey>>;

#[derive(Clone, Default)]
pub(in crate::types) struct SiteCopies {
    by_site: FxHashMap<CopySite, TakenCopies>,
}

impl SiteCopies {
    pub(super) fn record(&mut self, site: CopySite, copy: Option<CopyKey>) {
        self.by_site.entry(site).or_default().push(copy);
    }

    pub(super) fn taken_at(&self, site: &CopySite, reading: usize) -> Option<&CopyKey> {
        self.by_site.get(site)?.get(reading)?.as_ref()
    }

    pub(super) fn calls(&self, caller: &CopyKey, called: &CopyKey) -> bool {
        (self.taken()).any(|(site, _, key)| site.caller.as_ref() == Some(caller) && key == called)
    }

    pub(super) fn extends(&self, known: &Self) -> bool {
        (self.taken()).any(|(site, reading, key)| known.taken_at(site, reading) != Some(key))
    }

    pub(super) fn complete(&mut self, found: Self) {
        for (site, copies) in found.by_site {
            Self::fill(self.by_site.entry(site).or_default(), copies);
        }
    }

    fn fill(taken: &mut TakenCopies, found: TakenCopies) {
        taken.resize(taken.len().max(found.len()), None);
        for (copy, found) in taken.iter_mut().zip(found) {
            *copy = Self::looser(copy.take(), found);
        }
    }

    pub(super) fn looser(known: Option<CopyKey>, found: Option<CopyKey>) -> Option<CopyKey> {
        match (known, found) {
            (Some(known), Some(found)) if found.loosens(&known) => Some(found),
            (known, found) => known.or(found),
        }
    }

    fn taken(&self) -> impl Iterator<Item = (&CopySite, usize, &CopyKey)> {
        self.by_site.iter().flat_map(|(site, copies)| {
            (copies.iter().enumerate())
                .filter_map(move |(reading, copy)| Some((site, reading, copy.as_ref()?)))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::SiteCopies;
    use crate::core::BindingId;
    use crate::source::{SourceId, Span};
    use crate::types::field_copies::copy_key::CopyKey;
    use crate::types::field_copies::copy_site::CopySite;
    use crate::types::{GenericId, Type};

    struct SiteFixture;

    impl SiteFixture {
        const READER: BindingId = BindingId::from_index(0);
        const BOX: BindingId = BindingId::from_index(1);

        fn key(argument: Type) -> CopyKey {
            CopyKey::new(Self::READER, &[Type::Named(Self::BOX, vec![argument])])
        }

        fn open_key() -> CopyKey {
            Self::key(Type::Generic(GenericId::new(0)))
        }

        fn known_key() -> CopyKey {
            Self::key(Type::bool())
        }

        fn site() -> CopySite {
            CopySite {
                caller: None,
                type_text: None,
                reader: Self::READER,
                span: Span::new(SourceId::new(0), 0..1),
            }
        }

        fn taking(key: CopyKey) -> SiteCopies {
            let mut sites = SiteCopies::default();
            sites.record(Self::site(), Some(key));
            sites
        }
    }

    #[test]
    fn a_site_moves_to_a_copy_with_looser_arguments() {
        let mut sites = SiteFixture::taking(SiteFixture::known_key());
        sites.complete(SiteFixture::taking(SiteFixture::open_key()));
        let taken = sites.taken_at(&SiteFixture::site(), 0);
        assert_eq!(taken, Some(&SiteFixture::open_key()));
    }

    #[test]
    fn a_site_never_moves_to_a_copy_with_tighter_arguments() {
        let mut sites = SiteFixture::taking(SiteFixture::open_key());
        sites.complete(SiteFixture::taking(SiteFixture::known_key()));
        let taken = sites.taken_at(&SiteFixture::site(), 0);
        assert_eq!(taken, Some(&SiteFixture::open_key()));
    }

    #[test]
    fn a_site_that_takes_another_copy_extends_the_known_sites() {
        let known = SiteFixture::taking(SiteFixture::known_key());
        assert!(SiteFixture::taking(SiteFixture::open_key()).extends(&known));
        assert!(!SiteFixture::taking(SiteFixture::known_key()).extends(&known));
    }
}
