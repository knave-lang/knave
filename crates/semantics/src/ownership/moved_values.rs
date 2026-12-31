pub mod call_refills;
pub mod first_value_moves;
pub mod immediate_call;
pub mod refill_search;
pub mod refills;

use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::moved_place::MovedPlace;
use super::moving_read::MovingRead;
use super::taken_whole::TakenWhole;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::FieldPlace;

#[derive(Clone)]
pub enum MoveSite {
    Whole(MovingRead),
    Field {
        read: MovingRead,
        place: MovedPlace,
    },
    Captured {
        read: MovingRead,
        place: MovedPlace,
        whole: Option<TakenWhole>,
        is_decided: bool,
    },
}

impl MoveSite {
    pub fn span(&self) -> Span {
        self.read().span()
    }

    pub fn read(&self) -> MovingRead {
        match self {
            Self::Whole(read) | Self::Field { read, .. } | Self::Captured { read, .. } => *read,
        }
    }

    pub fn is_decided(&self) -> bool {
        match self {
            Self::Whole(_) | Self::Field { .. } => true,
            Self::Captured { is_decided, .. } => *is_decided,
        }
    }

    pub fn moved_place<'a>(&'a self, name: &'a str) -> &'a str {
        match self {
            Self::Whole(_) => name,
            Self::Captured {
                whole: Some(whole), ..
            } => whole.place.written(),
            Self::Field { place, .. } | Self::Captured { place, .. } => place.written(),
        }
    }

    pub fn borrowed_place(&self) -> Option<&str> {
        match self {
            Self::Whole(_) => None,
            Self::Field { place, .. } | Self::Captured { place, .. } => place.borrowed(),
        }
    }

    pub fn moves_closure_part(&self) -> bool {
        matches!(self, Self::Field { place, .. } if place.is_closure())
    }
}

pub type FieldPath = Vec<Rc<str>>;

#[derive(Clone)]
enum MovedValue {
    Whole(MovingRead),
    Fields(Vec<MovedField>),
}

#[derive(Clone)]
pub struct MovedField {
    path: FieldPath,
    site: MoveSite,
}

#[derive(Clone, Default)]
pub struct MovedValues {
    values: FxHashMap<BindingId, MovedValue>,
}

impl MovedValues {
    pub fn site_overlapping<'p>(
        &self,
        binding: BindingId,
        read: impl Iterator<Item = &'p str> + Clone,
    ) -> Option<MoveSite> {
        self.values.get(&binding)?.site_overlapping(read)
    }

    pub fn site_matched(&self, place: &FieldPlace, parts: &[FieldPath]) -> Option<MoveSite> {
        self.values.get(&place.root)?.site_matched(place, parts)
    }

    pub fn move_whole(&mut self, binding: BindingId, read: MovingRead) {
        self.values.insert(binding, MovedValue::Whole(read));
    }

    pub fn move_field(&mut self, binding: BindingId, path: FieldPath, site: MoveSite) {
        let moved = self
            .values
            .entry(binding)
            .or_insert_with(|| MovedValue::Fields(Vec::new()));
        moved.add_field(MovedField { path, site });
    }

    pub fn moved_since(&self, earlier: &MovedValues) -> MovedValues {
        let values = self
            .values
            .iter()
            .filter_map(|(binding, moved)| {
                let since = moved.moved_since(earlier.values.get(binding))?;
                Some((*binding, since))
            })
            .collect();
        MovedValues { values }
    }

    pub fn retain(&mut self, mut keep: impl FnMut(BindingId, Option<&MovedField>) -> bool) {
        self.values.retain(|binding, moved| match moved {
            MovedValue::Whole(_) => keep(*binding, None),
            MovedValue::Fields(fields) => {
                fields.retain(|field| keep(*binding, Some(field)));
                !fields.is_empty()
            }
        });
    }

    fn moved_again_by(&self, later: &MovedValues) -> MovedValues {
        let mut moved_again = self.clone();
        moved_again.retain(|binding, field| {
            (later.values.get(&binding)).is_some_and(|moved| moved.moves_again(field))
        });
        moved_again
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    pub fn merge(&mut self, other: MovedValues) {
        for (binding, moved) in other.values {
            match self.values.get_mut(&binding) {
                Some(existing) => existing.absorb(moved),
                None => {
                    self.values.insert(binding, moved);
                }
            }
        }
    }
}

impl MovedValue {
    fn site_overlapping<'p>(
        &self,
        read: impl Iterator<Item = &'p str> + Clone,
    ) -> Option<MoveSite> {
        match self {
            Self::Whole(read) => Some(MoveSite::Whole(*read)),
            Self::Fields(fields) => fields
                .iter()
                .find(|field| field.overlaps(read.clone()))
                .map(|field| field.site.clone()),
        }
    }

    fn site_matched(&self, place: &FieldPlace, parts: &[FieldPath]) -> Option<MoveSite> {
        match self {
            Self::Whole(read) => Some(MoveSite::Whole(*read)),
            Self::Fields(fields) => fields
                .iter()
                .find(|field| field.is_read_by_match(place, parts))
                .map(|field| field.site.clone()),
        }
    }

    fn moves_again(&self, earlier: Option<&MovedField>) -> bool {
        match self {
            Self::Whole(_) => true,
            Self::Fields(fields) => fields.iter().any(|field| field.moves_again(earlier)),
        }
    }

    fn add_field(&mut self, field: MovedField) {
        if let Self::Fields(fields) = self
            && !fields.iter().any(|moved| moved.path == field.path)
        {
            fields.push(field);
        }
    }

    fn moved_since(&self, earlier: Option<&MovedValue>) -> Option<MovedValue> {
        match (self, earlier) {
            (_, None) | (Self::Whole(_), Some(Self::Fields(_))) => Some(self.clone()),
            (_, Some(Self::Whole(_))) => None,
            (Self::Fields(fields), Some(Self::Fields(earlier))) => {
                Self::fields_moved_since(fields, earlier)
            }
        }
    }

    fn fields_moved_since(fields: &[MovedField], earlier: &[MovedField]) -> Option<MovedValue> {
        let since: Vec<MovedField> = fields
            .iter()
            .filter(|field| !earlier.iter().any(|moved| moved.path == field.path))
            .cloned()
            .collect();
        (!since.is_empty()).then_some(Self::Fields(since))
    }

    fn absorb(&mut self, other: MovedValue) {
        match other {
            Self::Whole(_) => *self = other,
            Self::Fields(fields) => fields.into_iter().for_each(|field| self.add_field(field)),
        }
    }
}

impl MovedField {
    pub fn path_of(place: &FieldPlace) -> FieldPath {
        place.path.iter().map(|label| label.name.clone()).collect()
    }

    pub fn path_within(place: &FieldPlace, field: Rc<str>) -> FieldPath {
        let mut path = Self::path_of(place);
        path.push(field);
        path
    }

    fn is_refilled_by(moved: Option<&Self>, place: &FieldPlace) -> bool {
        !place.reads_field() || moved.is_some_and(|field| field.is_captured_under(place))
    }

    fn is_read_by(moved: Option<&Self>, place: &FieldPlace) -> bool {
        moved.is_none_or(|field| field.overlaps(place.names()))
    }

    fn moves_again(&self, earlier: Option<&Self>) -> bool {
        let earlier_path = earlier.map_or(&[][..], |field| &field.path);
        self.overlaps(earlier_path.iter().map(|name| &**name))
    }

    fn is_captured_part(&self) -> bool {
        self.is_captured() && !self.path.is_empty()
    }

    fn is_captured(&self) -> bool {
        matches!(self.site, MoveSite::Captured { .. })
    }

    fn is_captured_under(&self, place: &FieldPlace) -> bool {
        self.is_captured() && self.path.len() >= place.path.len() && self.overlaps(place.names())
    }

    fn is_read_by_match(&self, place: &FieldPlace, parts: &[FieldPath]) -> bool {
        match self.site {
            MoveSite::Captured { .. } => parts
                .iter()
                .any(|part| self.overlaps(place.names().chain(part.iter().map(|name| &**name)))),
            _ => self.overlaps(place.names()),
        }
    }

    fn overlaps<'p>(&self, read: impl Iterator<Item = &'p str>) -> bool {
        self.path
            .iter()
            .zip(read)
            .all(|(moved, read)| **moved == *read)
    }
}
