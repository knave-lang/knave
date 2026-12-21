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

#[cfg(test)]
mod tests {
    use super::InferredText;
    use crate::core::PrimitiveType;
    use crate::types::Type;

    struct ParameterFixture;

    impl ParameterFixture {
        fn number() -> Type {
            Type::Primitive(PrimitiveType::I64)
        }

        fn shown(checked: Type, passed: Type) -> Type {
            InferredText::borrowed_parameter(&checked, &passed)
        }
    }

    #[test]
    fn a_shared_borrow_wraps_the_checked_type_in_ref() {
        let number = ParameterFixture::number();
        assert_eq!(
            ParameterFixture::shown(number.clone(), Type::shared(number.clone())),
            Type::shared(number)
        );
    }

    #[test]
    fn a_mutable_borrow_wraps_the_checked_type_in_mut() {
        let number = ParameterFixture::number();
        assert_eq!(
            ParameterFixture::shown(number.clone(), Type::mutable(number.clone())),
            Type::mutable(number)
        );
    }

    #[test]
    fn a_checked_reference_takes_no_second_wrapper() {
        let written = Type::shared(ParameterFixture::number());
        assert_eq!(
            ParameterFixture::shown(written.clone(), Type::shared(written.clone())),
            written
        );
    }

    #[test]
    fn a_parameter_passed_by_value_stays_bare() {
        let number = ParameterFixture::number();
        assert_eq!(
            ParameterFixture::shown(number.clone(), number.clone()),
            number
        );
    }
}
