use super::ty::Type;
use super::unifier::Unifier;

pub(super) struct OpenLiterals<'a> {
    unifier: &'a Unifier,
}

impl<'a> OpenLiterals<'a> {
    pub(super) fn new(unifier: &'a Unifier) -> Self {
        Self { unifier }
    }

    pub(super) fn held_by(&self, value: &Type) -> bool {
        match value {
            Type::Var(_) => self.held_by_variable(value),
            Type::Named(_, arguments) => self.held_by_any(arguments),
            Type::Function(_, parameters, _) => self.held_by_any(parameters),
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.held_by(inner),
            _ => false,
        }
    }

    fn held_by_variable(&self, variable: &Type) -> bool {
        match self.unifier.shallow(variable) {
            Type::Var(last) => self.unifier.literal_kind(last).is_some(),
            bound => self.held_by(&bound),
        }
    }

    fn held_by_any(&self, values: &[Type]) -> bool {
        values.iter().any(|value| self.held_by(value))
    }
}
