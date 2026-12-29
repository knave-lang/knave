use super::argument_places::ArgumentPlaces;
use super::kept_value_error::KeptValueError;
use super::kept_value_report::KeptValueReport;
use super::reached_storage::ReachedStorage;
use super::storage_place::StoragePlace;
use crate::diagnostic::Diagnostic;
use crate::ownership::lent_temporaries::ReachedValue;
use crate::ownership::returned::LocalBorrowsInRun;
use crate::types::TypedExpr;

pub struct KeptByArgument<'p> {
    argument: &'p TypedExpr,
    reached: ReachedValue<'p>,
    diagnostic: Diagnostic,
}

impl<'p> KeptByArgument<'p> {
    pub fn new(argument: &'p TypedExpr, reached: ReachedValue<'p>, diagnostic: Diagnostic) -> Self {
        Self {
            argument,
            reached,
            diagnostic,
        }
    }

    pub(super) fn value(&self) -> &'p TypedExpr {
        self.reached.value()
    }

    pub(super) fn report(
        self,
        local_borrows: &LocalBorrowsInRun,
        places: &ArgumentPlaces,
    ) -> KeptValueReport {
        let storage = self.reached_storage(places);
        let argument = places.innermost_around(self.argument);
        KeptValueReport::new(storage, argument, self.error_beside(local_borrows))
    }

    fn reached_storage(&self, places: &ArgumentPlaces) -> ReachedStorage {
        let value = places.temporary(self.reached.value());
        let storage = (self.reached.innermost_local()).map_or(value, StoragePlace::Local);
        let locals = self.reached.locals().map(StoragePlace::Local);
        let views = (self.reached.views().iter()).map(|view| places.temporary(view));
        ReachedStorage::new(storage, locals.chain(views).chain([value]))
    }

    fn error_beside(self, local_borrows: &LocalBorrowsInRun) -> KeptValueError {
        if local_borrows.name_the_place(self.argument) {
            KeptValueError::LeftToLocalBorrow
        } else {
            KeptValueError::Printed(self.diagnostic)
        }
    }
}
