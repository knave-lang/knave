use super::lending_types::LendingTypes;
use crate::types::{TemplateTies, Type};

pub struct VariableTies<'t> {
    lending: &'t dyn LendingTypes,
    result: &'t Type,
}

impl<'t> VariableTies<'t> {
    pub fn of(
        lending: &'t dyn LendingTypes,
        declared: &'t Type,
        called: &Type,
    ) -> Option<TemplateTies> {
        let (Type::Function(_, parameters, result), Type::Function(_, passed, _)) =
            (declared, called)
        else {
            return None;
        };
        if result.is_concrete() {
            return None;
        }
        let tied = Self { lending, result }.tied_positions(parameters, passed);
        (!tied.is_empty()).then(|| TemplateTies::holding(parameters, tied))
    }

    fn tied_positions(&self, parameters: &[Type], passed: &[Type]) -> Vec<usize> {
        (parameters.iter().zip(passed).enumerate())
            .filter(|(_, (parameter, passed))| self.ties_every_borrow(parameter, passed))
            .map(|(position, _)| position)
            .collect()
    }

    fn ties_every_borrow(&self, parameter: &Type, passed: &Type) -> bool {
        match parameter {
            Type::Ref(_, parameter) | Type::Mut(_, parameter) => {
                let passed = passed.referent();
                self.lending.include_behind(passed) && self.returns_every_borrow(parameter, passed)
            }
            _ => self.lending.include(passed) && self.returns_every_borrow(parameter, passed),
        }
    }

    fn returns_every_borrow(&self, parameter: &Type, passed: &Type) -> bool {
        if !self.lending.include(passed) {
            return true;
        }
        match (parameter, passed) {
            (Type::Generic(variable), _) => self.result.mentions(*variable),
            (Type::Named(_, parts), Type::Named(_, passed_parts)) => {
                !self.lending.include_apart_from_variables(parameter)
                    && (parts.iter().zip(passed_parts))
                        .all(|(part, passed)| self.returns_every_borrow(part, passed))
            }
            _ => false,
        }
    }
}
