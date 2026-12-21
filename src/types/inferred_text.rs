use std::rc::Rc;

use super::parameter_borrows::ParameterBorrows;
use super::ty::{Scheme, Type};
use crate::core::BindingId;

#[derive(Clone, Debug)]
pub struct InferredText {
    text: Rc<str>,
    scheme: Scheme,
    named_definition: Option<BindingId>,
}

impl InferredText {
    pub(super) fn new(text: Rc<str>, scheme: Scheme, named_definition: Option<BindingId>) -> Self {
        Self {
            text,
            scheme,
            named_definition,
        }
    }

    pub(super) fn text(&self) -> &Rc<str> {
        &self.text
    }

    pub(super) fn show_parameter_borrows(&mut self, borrows: &ParameterBorrows) {
        if let Some(scheme) = self.borrowing_scheme(borrows) {
            self.text = borrows.show(&scheme).into();
            self.scheme = scheme;
        }
    }

    fn borrowing_scheme(&self, borrows: &ParameterBorrows) -> Option<Scheme> {
        let passed = borrows.parameters_of(self.named_definition?)?;
        let Type::Function(kind, checked, result) = &self.scheme.body else {
            return None;
        };
        let borrowing: Vec<Type> = checked
            .iter()
            .zip(passed)
            .map(|(checked, passed)| Self::borrowed_parameter(checked, passed))
            .collect();
        Some(Scheme {
            body: Type::Function(*kind, borrowing, result.clone()),
            ..self.scheme.clone()
        })
    }

    fn borrowed_parameter(checked: &Type, passed: &Type) -> Type {
        match (checked, passed) {
            (Type::Ref(..) | Type::Mut(..), _) => checked.clone(),
            (_, Type::Ref(..)) => Type::shared(checked.clone()),
            (_, Type::Mut(..)) => Type::mutable(checked.clone()),
            _ => checked.clone(),
        }
    }
}
