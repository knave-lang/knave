use std::rc::Rc;

use crate::types::{TypedExpr, TypedExprKind, TypedStructExpr};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlacePath {
    fields: Vec<Rc<str>>,
}

impl PlacePath {
    pub fn start_of(place: &TypedExpr) -> &TypedExpr {
        match &place.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => Self::start_of(owner),
            _ => place,
        }
    }

    pub fn fields(&self) -> &[Rc<str>] {
        &self.fields
    }

    pub fn is_whole(&self) -> bool {
        self.fields.is_empty()
    }

    pub fn joined(&self, part: &[Rc<str>]) -> Self {
        self.fields.iter().chain(part).cloned().collect()
    }

    pub fn around(&self, depth: usize) -> Self {
        self.fields.iter().take(depth).cloned().collect()
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        (self.fields.iter().zip(&other.fields)).all(|(field, other_field)| field == other_field)
    }

    pub fn covers(&self, other: &Self) -> bool {
        other.fields.starts_with(&self.fields)
    }
}

impl FromIterator<Rc<str>> for PlacePath {
    fn from_iter<Fields: IntoIterator<Item = Rc<str>>>(fields: Fields) -> Self {
        Self {
            fields: fields.into_iter().collect(),
        }
    }
}
