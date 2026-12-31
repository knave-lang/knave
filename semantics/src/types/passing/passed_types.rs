use crate::core::PrimitiveType;
use crate::types::ty::Type;

pub(in crate::types) struct PassedTypes<'t> {
    pub(in crate::types) parameter: &'t Type,
    pub(in crate::types) argument: &'t Type,
}

impl<'t> PassedTypes<'t> {
    pub(in crate::types) fn new(parameter: &'t Type, argument: &'t Type) -> Self {
        Self {
            parameter,
            argument,
        }
    }

    pub(in crate::types) fn view_given_a_string(&self) -> Option<&'t Type> {
        let Type::Ref(_, view) = self.parameter else {
            return None;
        };
        Self::is_string_given_to_a_view(self.argument, self.parameter).then_some(view)
    }

    pub(in crate::types) fn hands_a_string_to_a_view(&self) -> bool {
        let (Type::Function(_, given, _), Type::Function(_, taken, _)) =
            (self.parameter, self.argument)
        else {
            return false;
        };
        (given.iter().zip(taken))
            .any(|(given, taken)| Self::is_string_given_to_a_view(given, taken))
    }

    fn is_string_given_to_a_view(given: &Type, taken: &Type) -> bool {
        *given == Type::Primitive(PrimitiveType::String)
            && taken.without_written_lifetimes() == Type::str_ref()
    }
}
