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

#[cfg(test)]
mod tests {
    use super::VariableTies;
    use crate::ownership::loans::BorrowHoldingTypes;
    use crate::typed_fixtures::TypedProgramFixture;
    use crate::types::Type;

    struct Called;

    impl Called {
        fn ties_its_argument(declared: &str, called: &str) -> bool {
            let source = format!(
                "(defstruct (titled a) :title (ref str) :item a)
                 (type probe (where (a) (fn ({declared} {called}) int)))
                 (defn probe (declared called) 1)"
            );
            let fixture = TypedProgramFixture::new(&source);
            let holding = BorrowHoldingTypes::new(fixture.program());
            let types: Vec<&Type> = (fixture.lambda("probe").params.iter())
                .map(|parameter| &parameter.ty)
                .collect();
            VariableTies::of(&holding, types[0], types[1])
                .is_some_and(|ties| ties.tie_at(0).is_some())
        }
    }

    #[test]
    fn an_argument_whose_every_borrow_is_in_the_result_is_tied() {
        for (declared, called) in [
            ("(fn ((vec a)) a)", "(fn ((vec (ref string))) (ref string))"),
            (
                "(fn ((ref (vec a))) a)",
                "(fn ((ref (vec (ref string)))) (ref string))",
            ),
        ] {
            assert!(Called::ties_its_argument(declared, called), "{declared}");
        }
    }

    #[test]
    fn an_argument_that_lends_nothing_is_not_tied() {
        for (declared, called) in [
            ("(fn ((vec a)) a)", "(fn ((vec int)) int)"),
            ("(fn ((ref (vec a))) a)", "(fn ((ref (vec int))) int)"),
        ] {
            assert!(!Called::ties_its_argument(declared, called), "{declared}");
        }
    }

    #[test]
    fn an_argument_with_a_borrow_that_the_result_leaves_out_is_not_tied() {
        for (declared, called) in [
            (
                "(fn ((pair a (ref string))) a)",
                "(fn ((pair (ref string) (ref string))) (ref string))",
            ),
            (
                "(fn ((titled a)) a)",
                "(fn ((titled (ref string))) (ref string))",
            ),
        ] {
            assert!(!Called::ties_its_argument(declared, called), "{declared}");
        }
    }
}
