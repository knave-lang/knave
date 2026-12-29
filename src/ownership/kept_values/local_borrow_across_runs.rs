use super::storage_place::StoragePlace;
use crate::diagnostic::Diagnostic;

#[derive(Debug)]
pub(super) struct LocalBorrowAcrossRuns {
    place: StoragePlace,
    diagnostic: Diagnostic,
}

impl LocalBorrowAcrossRuns {
    pub(super) fn new(place: StoragePlace, diagnostic: Diagnostic) -> Self {
        Self { place, diagnostic }
    }

    pub(super) fn place(&self) -> StoragePlace {
        self.place
    }

    pub(super) fn diagnostic(&self) -> &Diagnostic {
        &self.diagnostic
    }

    pub(super) fn prints_as(&self, diagnostic: &Diagnostic) -> bool {
        self.diagnostic.title() == diagnostic.title()
            && self.diagnostic.labels().eq(diagnostic.labels())
    }
}
