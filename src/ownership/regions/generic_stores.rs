use super::stored_arguments::Store;
use crate::types::{Type, TypedLambda};

pub(super) struct GenericStores<'l> {
    lambda: &'l TypedLambda,
}

impl<'l> GenericStores<'l> {
    pub(super) fn of(lambda: &'l TypedLambda) -> Self {
        Self { lambda }
    }

    pub(super) fn positions(&self) -> Vec<Store> {
        (self.lambda.params.iter().enumerate())
            .flat_map(|(target, parameter)| self.stores_into(target, &parameter.ty))
            .collect()
    }

    fn stores_into(&self, target: usize, changed: &Type) -> Vec<Store> {
        let Type::Mut(_, referent) = changed else {
            return Vec::new();
        };
        (self.lambda.params.iter().enumerate())
            .filter(|(value, _)| *value != target)
            .filter(|(_, stored)| !stored.ty.is_concrete() && referent.contains(&stored.ty))
            .map(|(value, _)| Store { target, value })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::checked_program::CheckedProgram;
    use super::GenericStores;

    struct StoresFixture;

    impl StoresFixture {
        fn positions(function: &str) -> Vec<(usize, usize)> {
            let checked = CheckedProgram::of(&format!(
                "{function}
                 (defn main () (prn 1))"
            ));
            (GenericStores::of(checked.lambda("probe!"))
                .positions()
                .iter())
            .map(|store| (store.target, store.value))
            .collect()
        }
    }

    #[test]
    fn a_changed_parameter_stores_each_parameter_of_its_generic_type() {
        let positions = StoresFixture::positions(
            "(defn probe! (count place value) (set! place value) (prn count))",
        );
        assert_eq!(positions, [(1, 2)]);
    }

    #[test]
    fn a_changed_parameter_of_a_known_type_stores_nothing() {
        let positions =
            StoresFixture::positions("(defn probe! (place (value int)) (set! place value))");
        assert!(positions.is_empty());
    }
}
