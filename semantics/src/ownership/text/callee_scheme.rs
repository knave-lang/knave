use std::borrow::Cow;

use crate::types::{GenericId, GenericParam, Scheme, Type};

mod callee_bounds;

use callee_bounds::CalleeBounds;

#[derive(Clone)]
pub struct CalleeScheme<'t> {
    declared: Cow<'t, Type>,
    generics: Cow<'t, [GenericParam]>,
}

impl<'t> CalleeScheme<'t> {
    pub fn new(declared: &'t Type, generics: &'t [GenericParam]) -> Self {
        Self {
            declared: Cow::Borrowed(declared),
            generics: Cow::Borrowed(generics),
        }
    }

    pub fn owned(scheme: Scheme) -> Self {
        Self {
            declared: Cow::Owned(scheme.body),
            generics: Cow::Owned(scheme.params),
        }
    }

    pub fn signature(&self) -> Option<(&[Type], &Type)> {
        match &*self.declared {
            Type::Function(_, parameters, result) => Some((parameters, result)),
            _ => None,
        }
    }

    pub fn unbounded_variables_taken_once(&self) -> Vec<GenericId> {
        (self.generics.iter())
            .filter(|param| param.bounds.is_empty() && self.takes_once(param.id))
            .map(|param| param.id)
            .collect()
    }

    fn takes_once(&self, generic: GenericId) -> bool {
        self.signature().is_some_and(|(parameters, _)| {
            let taking = (parameters.iter()).filter(|parameter| parameter.mentions(generic));
            taking.count() == 1
        })
    }

    pub fn declared(&self) -> &Type {
        &self.declared
    }

    pub fn bounds(&self) -> CalleeBounds<'_> {
        CalleeBounds::new(&self.generics)
    }
}
