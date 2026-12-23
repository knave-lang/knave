use std::fmt;
use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::source::Span;
use crate::types::fields::FieldTraitBindings;
use crate::types::open_literals::OpenScheme;
use crate::types::pasted_type::PastedType;
use crate::types::ty::{Bound, Scheme};

#[derive(Clone)]
pub struct SuggestedScheme {
    scheme: Scheme,
    bounded_fields: FxHashMap<BindingId, Rc<str>>,
    text: PastedType,
    for_callers: Option<Box<OpenScheme>>,
    unfit_floats: Vec<Span>,
}

impl SuggestedScheme {
    pub(in crate::types) fn new(
        scheme: Scheme,
        text: PastedType,
        fields: &FieldTraitBindings,
    ) -> Self {
        let bounds = scheme.params.iter().flat_map(|param| &param.bounds);
        let bounded_fields = bounds
            .filter_map(|bound| Some((bound.binding, Rc::clone(fields.field_of(bound.binding)?))))
            .collect();
        Self {
            scheme,
            bounded_fields,
            text,
            for_callers: None,
            unfit_floats: Vec::new(),
        }
    }

    pub(in crate::types) fn open_to_callers(self, scheme: OpenScheme) -> Self {
        Self {
            for_callers: Some(Box::new(scheme)),
            ..self
        }
    }

    pub(in crate::types) fn meeting_unfit_floats(self, unfit_floats: Vec<Span>) -> Self {
        Self {
            unfit_floats,
            ..self
        }
    }

    pub(in crate::types) fn for_callers(&self) -> Option<&OpenScheme> {
        self.for_callers.as_deref()
    }

    pub(in crate::types) fn unfit_floats(&self) -> &[Span] {
        &self.unfit_floats
    }

    pub(in crate::types) fn scheme(&self) -> &Scheme {
        &self.scheme
    }

    pub(in crate::types) fn field_of(&self, bound: &Bound) -> Option<&Rc<str>> {
        self.bounded_fields.get(&bound.binding)
    }
}

impl fmt::Display for SuggestedScheme {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.text.fmt(formatter)
    }
}
