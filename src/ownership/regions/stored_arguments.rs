use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{StoredFlows, Type, TypedLambda, TypedProgram};

#[derive(Clone)]
pub struct Store {
    pub target: usize,
    pub value: usize,
}

impl Store {
    pub fn between(flows: &StoredFlows, lambda: &TypedLambda) -> Vec<Store> {
        let values = Self::marked(lambda, &flows.values);
        Self::marked(lambda, &flows.targets)
            .into_iter()
            .flat_map(|target| {
                values
                    .iter()
                    .filter(move |value| **value != target)
                    .map(move |value| Store {
                        target,
                        value: *value,
                    })
            })
            .collect()
    }

    fn marked(lambda: &TypedLambda, bindings: &FxHashSet<BindingId>) -> Vec<usize> {
        lambda
            .params
            .iter()
            .enumerate()
            .filter(|(_, param)| bindings.contains(&param.binding))
            .map(|(position, _)| position)
            .collect()
    }
}

pub trait KeepingTypes {
    fn keep_a_borrow(&self, ty: &Type) -> bool;
}

impl KeepingTypes for TypedProgram {
    fn keep_a_borrow(&self, ty: &Type) -> bool {
        self.type_holds_borrow(ty)
    }
}

pub struct StoredArguments<'t> {
    parameters: &'t [Type],
}

impl<'t> StoredArguments<'t> {
    pub fn of(callee: &'t Type) -> Self {
        let parameters = match callee {
            Type::Function(_, parameters, _) => parameters.as_slice(),
            _ => &[],
        };
        Self { parameters }
    }

    pub fn sharing_a_type_variable(parameters: &[&Type]) -> Vec<Store> {
        let generics = (parameters.iter().enumerate())
            .filter(|(_, parameter)| matches!(parameter, Type::Generic(_)));
        generics
            .flat_map(|(value, generic)| {
                (parameters.iter().enumerate())
                    .filter(move |(_, parameter)| {
                        matches!(parameter, Type::Mut(_, referent) if referent.contains(generic))
                    })
                    .map(move |(target, _)| Store { target, value })
            })
            .collect()
    }

    pub fn stores(&self, keeping: &dyn KeepingTypes) -> Vec<Store> {
        self.parameters
            .iter()
            .enumerate()
            .flat_map(|(target, parameter)| self.stores_into(keeping, target, parameter))
            .collect()
    }

    pub fn stores_of_items(&self, keeping: &dyn KeepingTypes) -> Vec<Store> {
        let mut stores = self.stores(keeping);
        for (target, parameter) in self.parameters.iter().enumerate() {
            if let Type::Mut(_, referent) = parameter
                && let Type::Named(_, items) = referent.as_ref()
            {
                let borrowing: Vec<&Type> = (items.iter())
                    .filter(|item| keeping.keep_a_borrow(item))
                    .collect();
                stores.extend(self.item_stores_into(target, &borrowing));
            }
        }
        stores
    }

    fn item_stores_into(&self, target: usize, items: &[&Type]) -> Vec<Store> {
        (self.parameters.iter().enumerate())
            .filter(|(value, stored)| {
                *value != target
                    && matches!(stored, Type::Named(..))
                    && items
                        .iter()
                        .any(|item| stored.contains(item) && *item != *stored)
            })
            .map(|(value, _)| Store { target, value })
            .collect()
    }

    fn stores_into(
        &self,
        keeping: &dyn KeepingTypes,
        target: usize,
        parameter: &Type,
    ) -> Vec<Store> {
        let Type::Mut(_, referent) = parameter else {
            return Vec::new();
        };
        if !keeping.keep_a_borrow(referent) {
            return Vec::new();
        }
        self.parameters
            .iter()
            .enumerate()
            .filter(|(value, stored)| *value != target && referent.contains(stored))
            .map(|(value, _)| Store { target, value })
            .collect()
    }
}
