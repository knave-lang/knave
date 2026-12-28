use super::store::{Store, StoredPart};
use crate::types::{Type, TypedProgram};

pub struct StoredPosition {
    pub target: usize,
    pub value: usize,
}

pub struct StoredArguments<'t> {
    parameters: &'t [Type],
}

impl<'t> StoredArguments<'t> {
    const REFERENCE_OF_THE_TARGET: usize = 1;

    pub fn of(callee: &'t Type) -> Self {
        let parameters = match callee {
            Type::Function(_, parameters, _) => parameters.as_slice(),
            _ => &[],
        };
        Self { parameters }
    }

    pub fn positions(&self, program: &TypedProgram) -> impl Iterator<Item = StoredPosition> {
        (self.stores(program).into_iter()).map(|store| StoredPosition {
            target: store.target,
            value: store.value,
        })
    }

    pub(super) fn stores(&self, program: &TypedProgram) -> Vec<Store> {
        self.parameters
            .iter()
            .enumerate()
            .flat_map(|(target, parameter)| self.stores_into(program, target, parameter))
            .collect()
    }

    fn stores_into(&self, program: &TypedProgram, target: usize, parameter: &Type) -> Vec<Store> {
        let Type::Mut(_, referent) = parameter else {
            return Vec::new();
        };
        if !program.type_holds_borrow(referent) {
            return Vec::new();
        }
        self.parameters
            .iter()
            .enumerate()
            .filter(|(value, stored)| *value != target && referent.contains(stored))
            .map(|(value, _)| Store {
                target,
                value,
                part: StoredPart::Whole,
                crossed_references: Self::REFERENCE_OF_THE_TARGET,
                leading_references: Self::REFERENCE_OF_THE_TARGET,
            })
            .collect()
    }
}
