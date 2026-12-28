use crate::emit::store_targets::StoreTargets;
use crate::ownership::{CarriedType, FunctionFlow};

#[derive(Clone)]
pub struct ChosenFlow {
    pub flow: FunctionFlow,
    pub stores: StoreTargets,
}

impl ChosenFlow {
    pub fn of_nothing(parameters: usize) -> Self {
        Self {
            flow: FunctionFlow {
                result: CarriedType::Free,
                parameters: vec![CarriedType::Free; parameters],
            },
            stores: StoreTargets::default(),
        }
    }

    pub fn merged(mut self, other: Self) -> Self {
        self.stores.extend(other.stores.iter());
        let parameters = (self.flow.parameters.into_iter()).zip(other.flow.parameters);
        Self {
            flow: FunctionFlow {
                result: self.flow.result.merged(other.flow.result),
                parameters: parameters.map(|(one, two)| one.merged(two)).collect(),
            },
            stores: self.stores,
        }
    }
}
