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

#[cfg(test)]
mod tests {
    use super::ParameterLifetimes;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::layer_changes::LayerChanges;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::ownership::loans::loan_shapes::LoanShapes;

    struct ParameterFixture {
        source: LambdaSource,
    }

    impl ParameterFixture {
        fn new() -> Self {
            Self {
                source: LambdaSource::new(
                    "(defn main () (local n 1) (local v (vec (ref n))) (local item (at v 0)) (println item))",
                ),
            }
        }

        fn layers_received(&self, lifetimes: ParameterLifetimes) -> Vec<usize> {
            let shapes = LoanShapes::new(self.source.program());
            let mut changes = LayerChanges::new(&shapes);
            let lent = Holdings::from(LoanId::new(0));
            let received = lifetimes.received(lent, self.source.binder("item"), &mut changes);
            (received.loans())
                .flat_map(|(layer, _)| layer.depths().depths())
                .map(|depth| depth.index())
                .collect()
        }
    }

    #[test]
    fn only_a_parameter_of_one_lifetime_holds_a_loan_at_every_layer() {
        let fixture = ParameterFixture::new();
        assert_eq!(fixture.layers_received(ParameterLifetimes::Separate), [0]);
        assert_eq!(fixture.layers_received(ParameterLifetimes::Shared), [0, 1]);
    }
}
