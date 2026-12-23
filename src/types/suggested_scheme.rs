use std::fmt;
use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::fields::FieldTraitBindings;
use super::open_scheme::OpenScheme;
use super::pasted_type::PastedType;
use super::ty::{Bound, Scheme};
use crate::core::BindingId;

#[derive(Clone)]
pub struct SuggestedScheme {
    scheme: Scheme,
    bounded_fields: FxHashMap<BindingId, Rc<str>>,
    text: PastedType,
    for_callers: Option<Box<OpenScheme>>,
}

impl SuggestedScheme {
    pub(super) fn new(scheme: Scheme, text: PastedType, fields: &FieldTraitBindings) -> Self {
        let bounds = scheme.params.iter().flat_map(|param| &param.bounds);
        let bounded_fields = bounds
            .filter_map(|bound| Some((bound.binding, Rc::clone(fields.field_of(bound.binding)?))))
            .collect();
        Self {
            scheme,
            bounded_fields,
            text,
            for_callers: None,
        }
    }

    pub(super) fn open_to_callers(self, scheme: OpenScheme) -> Self {
        Self {
            for_callers: Some(Box::new(scheme)),
            ..self
        }
    }

    pub(super) fn for_callers(&self) -> Option<&OpenScheme> {
        self.for_callers.as_deref()
    }

    pub(super) fn scheme(&self) -> &Scheme {
        &self.scheme
    }

    pub(super) fn field_of(&self, bound: &Bound) -> Option<&Rc<str>> {
        self.bounded_fields.get(&bound.binding)
    }
}

impl fmt::Display for SuggestedScheme {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.text.fmt(formatter)
    }
}
