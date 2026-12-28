use super::store::{Store, StoredPart};
use crate::types::{Type, TypedLambda, TypedProgram};

pub(super) struct StoredArguments<'t> {
    parameters: Vec<&'t Type>,
}

impl<'t> StoredArguments<'t> {
    const REFERENCE_OF_THE_TARGET: usize = 1;

    pub(super) fn of_callee(callee: &'t Type) -> Self {
        Self {
            parameters: callee.parameters().unwrap_or_default().iter().collect(),
        }
    }

    pub(super) fn of_lambda(lambda: &'t TypedLambda) -> Self {
        Self {
            parameters: lambda.params.iter().map(|param| &param.ty).collect(),
        }
    }

    pub(super) fn in_borrowing_places(&self, program: &TypedProgram) -> Vec<Store> {
        (self.changed_places())
            .filter(|(_, referent)| program.type_holds_borrow(referent))
            .flat_map(|(target, referent)| self.stores_into(target, referent))
            .collect()
    }

    pub(super) fn of_generic_values(&self) -> Vec<Store> {
        (self.changed_places())
            .flat_map(|(target, referent)| self.stores_into(target, referent))
            .filter(|store| !self.parameters[store.value].is_concrete())
            .collect()
    }

    fn changed_places(&self) -> impl Iterator<Item = (usize, &'t Type)> {
        (self.parameters.iter().enumerate()).filter_map(|(position, parameter)| match parameter {
            Type::Mut(_, referent) => Some((position, referent.as_ref())),
            _ => None,
        })
    }

    fn stores_into(&self, target: usize, referent: &Type) -> impl Iterator<Item = Store> {
        (self.parameters.iter().enumerate())
            .filter(move |(value, stored)| *value != target && referent.contains(stored))
            .map(move |(value, _)| Store {
                target,
                value,
                part: StoredPart::Whole,
                crossed_references: Self::REFERENCE_OF_THE_TARGET,
                leading_references: Self::REFERENCE_OF_THE_TARGET,
            })
    }
}

#[cfg(test)]
mod tests {
    use super::super::checked_program::CheckedProgram;
    use super::StoredArguments;

    struct StoresFixture;

    impl StoresFixture {
        fn of_generic_values(function: &str) -> Vec<(usize, usize)> {
            let checked = CheckedProgram::of(&format!(
                "{function}
                 (defn main () (prn 1))"
            ));
            (StoredArguments::of_lambda(checked.lambda("probe!"))
                .of_generic_values()
                .iter())
            .map(|store| (store.target, store.value))
            .collect()
        }
    }

    #[test]
    fn a_changed_parameter_stores_each_parameter_of_its_generic_type() {
        let positions = StoresFixture::of_generic_values(
            "(defn probe! (count place value) (set! place value) (prn count))",
        );
        assert_eq!(positions, [(1, 2)]);
    }

    #[test]
    fn a_changed_parameter_of_a_known_type_stores_nothing() {
        let positions = StoresFixture::of_generic_values(
            "(defn probe! (place (value int)) (set! place value))",
        );
        assert!(positions.is_empty());
    }
}
