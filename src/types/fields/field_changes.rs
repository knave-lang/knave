use super::field_reader::FieldReader;
use super::reader_places::ReaderPlaces;
use crate::core::BindingId;
use crate::types::call_order::ChangedArguments;
use crate::types::passing::{ParameterModes, PassedCall};
use crate::types::typed::TypedExpr;

pub(in crate::types) struct FieldChanges<'r> {
    read: ReaderPlaces<'r>,
    arguments: ChangedArguments<'r>,
}

impl<'r> FieldChanges<'r> {
    pub(in crate::types) fn new(reader: &'r FieldReader, modes: &'r ParameterModes) -> Self {
        Self {
            read: ReaderPlaces::new(reader),
            arguments: ChangedArguments::new(modes),
        }
    }

    pub(super) fn arguments_of<'e>(&self, call: PassedCall<'e>) -> Vec<(usize, &'e TypedExpr)> {
        self.arguments.of(call)
    }

    pub(super) fn reads_owner(&self, place: &TypedExpr) -> bool {
        self.read.reach(place)
    }

    pub(in crate::types) fn changed_roots(&self, expr: &TypedExpr) -> Vec<BindingId> {
        let changed = self.places(expr).into_iter();
        changed.filter_map(TypedExpr::place_root).collect()
    }

    pub(in crate::types) fn places<'e>(&self, expr: &'e TypedExpr) -> Vec<&'e TypedExpr> {
        let mut places = Vec::new();
        self.add_places(expr, &mut places);
        places
    }

    fn add_places<'e>(&self, expr: &'e TypedExpr, places: &mut Vec<&'e TypedExpr>) {
        let changed = self.arguments.places_changed_by(expr).into_iter();
        places.extend(changed.filter(|place| self.reads_owner(place)));
        for child in expr.children() {
            self.add_places(child, places);
        }
    }
}
