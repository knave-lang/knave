use super::changed_holdings::ChangedHoldings;
use super::held_value::HeldValue;
use super::holdings::Holdings;
use super::layer_changes::LayerChanges;
use super::lent_at_every_layer::LentAtEveryLayer;
use crate::ownership::result_ties::ResultTies;
use crate::types::{Type, TypedBinder, TypedLambda};

#[derive(Clone, Copy)]
pub struct KnownClosure<'w> {
    pub lambda: &'w TypedLambda,
    pub ty: &'w Type,
    pub parameters: ParameterLifetimes,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum ParameterLifetimes {
    Separate,
    Shared,
}

impl KnownClosure<'_> {
    pub fn kept_whole(&self, ties: &ResultTies<'_>) -> Holdings {
        match self.parameters {
            ParameterLifetimes::Separate => Holdings::default(),
            ParameterLifetimes::Shared => ties
                .closure_parameters_reaching_the_result(self.lambda, self.ty)
                .map(|parameter| Holdings::from(HeldValue::of(parameter)))
                .fold(Holdings::default(), Holdings::merged),
        }
    }
}

impl ParameterLifetimes {
    pub fn taken(self, passed: Holdings, evaluated: Holdings) -> Holdings {
        match self {
            Self::Separate => passed,
            Self::Shared => passed.merged(evaluated),
        }
    }

    pub fn received<'w>(
        self,
        passed: Holdings,
        parameter: &'w TypedBinder,
        changes: &mut LayerChanges<'w>,
    ) -> Holdings {
        match self {
            Self::Separate => passed,
            Self::Shared => {
                ChangedHoldings::new(passed, changes).by(LentAtEveryLayer { ty: &parameter.ty })
            }
        }
    }
}
